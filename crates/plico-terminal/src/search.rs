//! Newest-first, incremental find following MyGO plugins/terminal/search.go
//! at 492277acc. Rio supplies grid positions, including wide and wrapped text.
use super::*;
use rio_vt::crosswords::search::{Match, RegexSearch};

const BUDGET: Duration = Duration::from_millis(4);
const LIMIT: usize = 50_000;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchStatus {
    /// Zero-based index from newest to oldest.
    pub selected: Option<usize>,
    pub total: usize,
    pub searching: bool,
    pub truncated: bool,
    pub invalid: bool,
}

pub(super) struct Search {
    query: String,
    regex: Option<RegexSearch>,
    hits: Vec<Match>,
    selected: usize,
    bottom: Option<Pos>,
    dirty: bool,
    truncated: bool,
    // Position in the stream, independent of the moving viewport.
    anchor: Option<(i64, usize)>,
    base: i64,
    reveal: bool,
}

impl Search {
    fn new(query: &str) -> Self {
        let mut pattern = String::from("(?i:");
        for c in query.chars() {
            if r"\.+*?()|[]{}^$".contains(c) {
                pattern.push('\\');
            }
            pattern.push(c);
        }
        pattern.push(')');
        Self {
            query: query.into(),
            regex: RegexSearch::new(&pattern).ok(),
            hits: Vec::new(),
            selected: 0,
            bottom: None,
            dirty: true,
            truncated: false,
            anchor: None,
            base: 0,
            reveal: true,
        }
    }

    fn status(&self) -> SearchStatus {
        SearchStatus {
            selected: (!self.hits.is_empty()).then_some(self.selected),
            total: self.hits.len(),
            searching: self.regex.is_some() && (self.bottom.is_some() || self.dirty),
            truncated: self.truncated,
            invalid: self.regex.is_none(),
        }
    }

    fn location(&self, index: usize) -> (i64, usize) {
        let p = self.hits[index].start();
        (self.base + i64::from(p.row.0), p.col.0)
    }

    fn step(&mut self, term: &mut Terminal, budget: Duration) {
        let Some(regex) = &mut self.regex else { return };
        let started = Instant::now();
        let top = -(term.history_size() as i32);
        if self.dirty {
            self.dirty = false;
            self.base = term.lines_evicted() as i64 - i64::from(top);
            self.hits.clear();
            self.selected = 0;
            self.truncated = false;
            self.bottom = Some(Pos::new(
                Line(term.screen_lines() as i32 - 1),
                Column(term.columns() - 1),
            ));
        }
        let last = Column(term.columns() - 1);
        let lookback = (self.query.len().saturating_mul(2).div_ceil(term.columns()) + 1) as i32;
        while let Some(bottom) = self.bottom {
            let first = (bottom.row.0 - 15).max(top);
            // A literal may span a soft wrap. Look behind only far enough for
            // one match, even if a log contains thousands of wrapped rows.
            let mut lower = first;
            while lower > top
                && first - lower < lookback
                && term.grid[Line(lower - 1)]
                    .inner
                    .last()
                    .is_some_and(|s| s.wrapline())
            {
                lower -= 1;
            }
            let first_cell = Pos::new(Line(lower), Column(0));
            while let Some(cursor) = self.bottom {
                let Some(hit) = term
                    .regex_search_left(regex, cursor, first_cell)
                    .filter(|hit| hit.end().row.0 >= first)
                else {
                    self.bottom = (first > top).then_some(Pos::new(Line(first - 1), last));
                    break;
                };
                let p = *hit.start();
                if self.hits.len() == LIMIT {
                    self.truncated = true;
                    self.bottom = None;
                    break;
                }
                if self.anchor == Some((self.base + i64::from(p.row.0), p.col.0)) {
                    self.selected = self.hits.len();
                }
                self.hits.push(hit);
                self.bottom = if p.col.0 != 0 {
                    Some(Pos::new(p.row, Column(p.col.0 - 1)))
                } else {
                    (p.row.0 > top).then_some(Pos::new(Line(p.row.0 - 1), last))
                };
                if self.bottom.is_none_or(|next| next.row.0 < first)
                    || (self.hits.len().is_multiple_of(32) && started.elapsed() >= budget)
                {
                    break;
                }
            }
            if started.elapsed() >= budget {
                break;
            }
        }
        if self.reveal && !self.hits.is_empty() {
            self.reveal = false;
            self.show(term);
        }
        if self.bottom.is_none() && self.anchor.is_some() {
            self.anchor = (!self.hits.is_empty()).then(|| self.location(self.selected));
        }
    }

    fn show(&self, term: &mut Terminal) {
        let hit = &self.hits[self.selected];
        let offset = term.display_offset() as i32;
        let rows = term.screen_lines() as i32;
        let line = hit.start().row.0;
        if line < -offset || hit.end().row.0 >= rows - offset {
            term.scroll_display(Scroll::Delta(rows / 2 - line - offset));
        }
    }
}

impl TerminalWidget {
    pub(super) fn invalidate_search(&mut self) {
        if let Some(search) = &mut self.search {
            search.dirty = true;
        }
    }

    /// Current query, empty when there is no search.
    pub fn search_query(&self) -> &str {
        self.search.as_ref().map_or("", |s| &s.query)
    }

    /// Start or continue literal, case-insensitive find. Call again next frame
    /// while searching and after output changes. An empty query releases all state.
    pub fn search(&mut self, query: &str) -> SearchStatus {
        if query.is_empty() {
            self.search = None;
            return SearchStatus::default();
        }
        if self.search.as_ref().is_none_or(|s| s.query != query) {
            self.search = Some(Box::new(Search::new(query)));
        }
        let search = self.search.as_mut().unwrap();
        if search.status().searching {
            search.step(&mut self.terminal.lock(), BUDGET);
        }
        search.status()
    }

    /// Move toward older output, or toward newer output when reversed.
    pub fn select_search_match(&mut self, reverse: bool) -> SearchStatus {
        let Some(s) = self.search.as_mut() else {
            return SearchStatus::default();
        };
        let count = s.hits.len();
        if count != 0 && !s.dirty {
            s.selected = (s.selected + if reverse { count - 1 } else { 1 }) % count;
            s.anchor = Some(s.location(s.selected));
            s.show(&mut self.terminal.lock());
        }
        s.status()
    }

    pub(super) fn paint_search(&self, scene: &mut Scene, offset: usize) {
        let Some(s) = self.search.as_ref().filter(|s| !s.dirty) else {
            return;
        };
        let top = -(offset as i32);
        let bottom = top + self.size.rows as i32 - 1;
        let start = s.hits.partition_point(|hit| hit.start().row.0 > bottom);
        for (index, hit) in s.hits.iter().enumerate().skip(start) {
            if hit.end().row.0 < top {
                break;
            }
            let tint = if index == s.selected {
                Color::from_rgba8(255, 155, 35, 150)
            } else {
                Color::from_rgba8(255, 215, 60, 75)
            };
            for row in top.max(hit.start().row.0)..=bottom.min(hit.end().row.0) {
                let left = if row == hit.start().row.0 {
                    hit.start().col.0
                } else {
                    0
                };
                let right = if row == hit.end().row.0 {
                    hit.end().col.0 + 1
                } else {
                    self.size.columns
                };
                let y = f64::from(row - top) * f64::from(self.line_height);
                let w = f64::from(self.cell_width);
                let rect = Rect::new(
                    left as f64 * w,
                    y,
                    right as f64 * w,
                    y + f64::from(self.line_height),
                );
                scene.fill(Fill::NonZero, Affine::IDENTITY, tint, None, &rect);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finish(t: &mut TerminalWidget, q: &str) -> SearchStatus {
        for _ in 0..100 {
            let status = t.search(q);
            if !status.searching {
                return status;
            }
        }
        panic!("search stalled");
    }

    #[test]
    fn search_literal_case_wrap_and_navigation() {
        let mut t = TerminalWidget::headless(12, 3);
        t.feed(b"xyz[.] abc42 abc42\r\nabc42");
        assert_eq!(finish(&mut t, "[.]").total, 1);
        assert_eq!(finish(&mut t, "ABC42").total, 3);
        assert_eq!(t.select_search_match(false).selected, Some(1));
        assert_eq!(finish(&mut t, "ABC42").selected, Some(1));
        assert_eq!(t.select_search_match(true).selected, Some(0));
        assert_eq!(t.select_search_match(true).selected, Some(2));
        assert_eq!(t.select_search_match(false).selected, Some(0));
        assert_eq!(t.search(""), SearchStatus::default());
        assert!(t.search.is_none());
        assert!(t.take_input().is_empty());
    }

    #[test]
    fn search_history_in_slices_and_preserve_manual_selection() {
        let mut t = TerminalWidget::headless(16, 3);
        for i in 0..70 {
            t.feed(format!("test{i}\r\n").as_bytes());
        }
        let mut search = Search::new("test");
        search.step(&mut t.terminal.lock(), Duration::ZERO);
        assert!(search.status().searching);
        t.search = Some(Box::new(search));
        assert_eq!(finish(&mut t, "test").total, 70);
        t.select_search_match(true);
        assert!(t.visible_line(0).contains("test0"));
        t.feed(b"test70");
        let status = finish(&mut t, "test");
        assert_eq!(status.total, 71);
        assert_eq!(status.selected, Some(70));
        t.select_search_match(false);
        assert!(t.visible_line(2).contains("test70"));
    }

    #[test]
    fn search_chinese_tracks_grid_cells_and_hard_breaks() {
        let mut t = TerminalWidget::headless(6, 3);
        t.feed("abcd中文\r\n你好".as_bytes());
        assert_eq!(finish(&mut t, "中文").total, 1);
        let range = &t.search.as_ref().unwrap().hits[0];
        assert_eq!(*range.start(), Pos::new(Line(0), Column(4)));
        assert_eq!(*range.end(), Pos::new(Line(1), Column(1)));
        let mut scene = Scene::new();
        t.paint_search(&mut scene, 0);
        assert_eq!(scene.commands.len(), 2);
        assert_eq!(finish(&mut t, "文你").total, 0);
    }

    #[test]
    fn search_over_a_batch_boundary_does_not_duplicate_a_wrapped_hit() {
        let mut t = TerminalWidget::headless(8, 17);
        t.feed(
            b"1234567abc
abc",
        );
        let mut s = Search::new("abc");
        s.step(&mut t.terminal.lock(), Duration::ZERO);
        assert_eq!(s.hits.len(), 2);
        assert_eq!(*s.hits[1].start(), Pos::new(Line(0), Column(7)));
        t.search = Some(Box::new(s));
        assert_eq!(finish(&mut t, "abc").total, 2);
    }

    #[test]
    fn search_is_scoped_to_the_active_screen_and_preserves_selection() {
        let mut t = TerminalWidget::headless(16, 3);
        t.feed(b"original");
        t.select_all();
        let selection = t.selected_text().unwrap();
        assert_eq!(finish(&mut t, "original").total, 1);
        assert_eq!(t.selected_text().as_deref(), Some(selection.as_str()));
        t.feed(b"\x1b[?1049hother");
        assert_eq!(finish(&mut t, "original").total, 0);
        t.feed(b"\x1b[?1049l");
        assert_eq!(finish(&mut t, "original").total, 1);
    }
}
