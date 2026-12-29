//! Visual grapheme edges following MyGO internal/text/caret.go at
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
use super::ParagraphLayout;
use std::{collections::BTreeMap, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

/// A UTF-8 caret at the leading edge of the following grapheme or trailing
/// edge of the preceding one. These edges differ at bidi and wrap boundaries.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct VisualCaret {
    /// Logical UTF-8 offset.
    pub byte: usize,
    /// True for the trailing edge of the previous logical grapheme.
    pub upstream: bool,
}

impl VisualCaret {
    /// Pair a byte index with a measured bidi or wrapping affinity.
    pub const fn new(byte: usize, upstream: bool) -> Self {
        Self { byte, upstream }
    }

    /// Trailing edge of the preceding grapheme.
    pub const fn upstream(byte: usize) -> Self {
        Self::new(byte, true)
    }

    /// Leading edge of the following grapheme.
    pub const fn downstream(byte: usize) -> Self {
        Self::new(byte, false)
    }
}

#[derive(Clone)]
struct Cell {
    bytes: Range<usize>,
    bounds: [f32; 4],
    rtl: bool,
}

impl Cell {
    fn edge(&self, right: bool) -> VisualCaret {
        let upstream = right != self.rtl;
        VisualCaret::new(
            if upstream {
                self.bytes.end
            } else {
                self.bytes.start
            },
            upstream,
        )
    }
}

/// Geometry for keyboard editing from the same shaped clusters used for painting.
pub struct VisualCarets {
    lines: Vec<Vec<Cell>>,
    // Logical neighbours for affinity resolution, indexed separately from visual order.
    by_start: BTreeMap<usize, (usize, usize)>,
    by_end: BTreeMap<usize, (usize, usize)>,
    rtl_lines: Vec<bool>,
}

impl VisualCarets {
    /// Index logical grapheme boundaries against the laid-out visual runs.
    pub fn new(layout: &ParagraphLayout, text: &str) -> Self {
        let mut clusters = Vec::new();
        layout.visit_visible_characters(
            text,
            0.0..layout.metrics().height + 1.,
            |start, bounds, rtl| {
                if start < text.len() && text.is_char_boundary(start) {
                    clusters.push((start, bounds, rtl));
                }
            },
        );
        clusters.sort_by_key(|cluster| cluster.0);
        let mut cells = Vec::<Cell>::new();
        let mut cluster_index = 0;
        for (start, grapheme) in text.grapheme_indices(true) {
            let end = start + grapheme.len();
            while clusters
                .get(cluster_index + 1)
                .is_some_and(|c| c.0 <= start)
            {
                cluster_index += 1;
            }
            let Some(&(cluster_start, mut bounds, rtl)) = clusters.get(cluster_index) else {
                continue;
            };
            if cluster_start > start {
                if let Some(bounds) = layout.caret_rect(start) {
                    cells.push(Cell {
                        bytes: start..end,
                        bounds,
                        rtl: false,
                    });
                }
                continue;
            }
            let cluster_end = clusters.get(cluster_index + 1).map_or(text.len(), |c| c.0);
            if cluster_start < start || cluster_end > end {
                // Multiple graphemes can share one ligature cluster.
                let count = text[cluster_start..cluster_end]
                    .graphemes(true)
                    .count()
                    .max(1) as f32;
                let pos = text[cluster_start..start].graphemes(true).count() as f32;
                let width = (bounds[2] - bounds[0]) / count;
                bounds[0] += width * if rtl { count - pos - 1. } else { pos };
                bounds[2] = bounds[0] + width;
            }
            while clusters.get(cluster_index + 1).is_some_and(|c| c.0 < end) {
                cluster_index += 1;
                let other = clusters[cluster_index].1;
                bounds[0] = bounds[0].min(other[0]);
                bounds[2] = bounds[2].max(other[2]);
            }
            let bytes = if matches!(grapheme, "\n" | "\r\n" | "\u{2028}" | "\u{2029}") {
                bounds[2] = bounds[0];
                start..start
            } else {
                start..end
            };
            cells.push(Cell { bytes, bounds, rtl });
        }
        if (text.is_empty() || text.ends_with(['\n', '\u{2028}', '\u{2029}']))
            && let Some(mut bounds) = layout.caret_rect(text.len())
        {
            bounds[2] = bounds[0];
            cells.push(Cell {
                bytes: text.len()..text.len(),
                bounds,
                rtl: false,
            });
        }
        cells.sort_by(|a, b| {
            a.bounds[1]
                .total_cmp(&b.bounds[1])
                .then_with(|| a.bounds[0].total_cmp(&b.bounds[0]))
        });
        let mut lines: Vec<Vec<Cell>> = Vec::new();
        for cell in cells {
            if lines
                .last()
                .is_none_or(|line| (line[0].bounds[1] - cell.bounds[1]).abs() > 0.01)
            {
                lines.push(Vec::new());
            }
            lines.last_mut().unwrap().push(cell);
        }
        let mut by_start = BTreeMap::new();
        let mut by_end = BTreeMap::new();
        let mut rtl_lines = Vec::new();
        let mut paragraph_end = 0;
        let mut rtl = false;
        for (i, line) in lines.iter().enumerate() {
            let first = line.iter().map(|c| c.bytes.start).min().unwrap();
            if first >= paragraph_end {
                let rest = &text[first..];
                paragraph_end = rest
                    .find(['\n', '\u{2028}', '\u{2029}'])
                    .map_or(text.len(), |at| {
                        first + at + rest[at..].chars().next().unwrap().len_utf8()
                    });
                rtl = unicode_bidi::get_base_direction(&text[first..paragraph_end])
                    == unicode_bidi::Direction::Rtl;
            }
            rtl_lines.push(rtl);
            for (j, cell) in line.iter().enumerate() {
                by_start.insert(cell.bytes.start, (i, j));
                by_end.insert(cell.bytes.end, (i, j));
            }
        }
        Self {
            lines,
            by_start,
            by_end,
            rtl_lines,
        }
    }

    fn location(&self, caret: VisualCaret) -> Option<(usize, usize, [f32; 4])> {
        let preferred = if caret.upstream {
            &self.by_end
        } else {
            &self.by_start
        };
        let fallback = if caret.upstream {
            &self.by_start
        } else {
            &self.by_end
        };
        let &(line, index) = preferred
            .get(&caret.byte)
            .or_else(|| fallback.get(&caret.byte))?;
        let cell = &self.lines[line][index];
        let trailing = caret.byte == cell.bytes.end;
        let x = if trailing != cell.rtl {
            cell.bounds[2]
        } else {
            cell.bounds[0]
        };
        Some((line, index, [x, cell.bounds[1], x + 1., cell.bounds[3]]))
    }

    /// Bounds in local paragraph coordinates, retaining bidi or wrap affinity.
    pub fn caret_rect(&self, caret: VisualCaret) -> Option<[f32; 4]> {
        Some(self.location(caret)?.2)
    }

    /// Returns the edge reached and the logical grapheme crossed, if any.
    pub fn step(&self, from: VisualCaret, right: bool) -> Option<(VisualCaret, Range<usize>)> {
        let (line, index, rect) = self.location(from)?;
        let cells = &self.lines[line];
        let next = if right {
            cells[index..]
                .iter()
                .find(|c| c.bounds[2] > rect[0] + 0.001)
        } else {
            cells[..=index]
                .iter()
                .rev()
                .find(|c| c.bounds[0] < rect[0] - 0.001)
        };
        if let Some(cell) = next {
            return Some((cell.edge(right), cell.bytes.clone()));
        }
        let adjacent = if self.rtl_lines[line] != right {
            line.checked_add(1)?
        } else {
            line.checked_sub(1)?
        };
        let cells = self.lines.get(adjacent)?;
        let edge = if right { cells.first()? } else { cells.last()? }.edge(!right);
        let (first, last) = if line < adjacent {
            (&self.lines[line], cells)
        } else {
            (cells, &self.lines[line])
        };
        let previous_end = first.iter().map(|c| c.bytes.end).max()?;
        let next_start = last.iter().map(|c| c.bytes.start).min()?;
        if previous_end < next_start {
            let forward = adjacent > line;
            let edge = VisualCaret::new(if forward { next_start } else { previous_end }, !forward);
            return Some((edge, previous_end..next_start));
        }
        Some((edge, next_start..next_start))
    }
}

/// Move or extend a shaped text selection by one visual grapheme. The callbacks
/// allow both flat paragraphs and virtualized multi-paragraph editors to share
/// the same disjoint selection and affinity rules.
pub fn move_visual_selection(
    buffer: &plico::TextBuffer,
    right: bool,
    extend: bool,
    rect: impl Fn(VisualCaret) -> Option<[f32; 4]>,
    step: impl Fn(VisualCaret, bool) -> Option<(VisualCaret, Range<usize>)>,
) {
    let (head, anchor) = buffer.selection_bytes();
    let (mut ranges, affinity) = buffer.visual_selection().unwrap_or_else(|| {
        let ranges = if head == anchor {
            Vec::new()
        } else {
            std::iter::once(head.min(anchor)..head.max(anchor)).collect()
        };
        (ranges, [false; 2])
    });
    let head = VisualCaret::new(head, affinity[0]);
    let anchor = VisualCaret::new(anchor, affinity[1]);
    let next = if !extend && !ranges.is_empty() {
        let head_rect = rect(head);
        let anchor_rect = rect(anchor);
        let head_first = match (head_rect, anchor_rect) {
            (Some(h), Some(a)) if (h[1] - a[1]).abs() < 0.01 => h[0] < a[0],
            _ => head.byte < anchor.byte,
        };
        if head_first != right { head } else { anchor }
    } else {
        let Some((next, crossed)) = step(head, right) else {
            return;
        };
        if extend && !crossed.is_empty() {
            toggle_range(&mut ranges, crossed);
        }
        next
    };
    let anchor = if extend {
        anchor
    } else {
        ranges.clear();
        next
    };
    buffer.select_visual(
        next.byte,
        anchor.byte,
        [next.upstream, anchor.upstream],
        ranges,
    );
}

// Crossing a grapheme adds it when extending the gesture and removes it
// when retracing it. Adjacent logical pieces merge even across bidi runs.
fn toggle_range(ranges: &mut Vec<Range<usize>>, crossed: Range<usize>) {
    let mut edges: Vec<_> = ranges
        .drain(..)
        .chain(std::iter::once(crossed))
        .flat_map(|r| [r.start, r.end])
        .collect();
    edges.sort_unstable();
    let mut i = 0;
    let mut start = None;
    while i < edges.len() {
        let edge = edges[i];
        let count = edges[i..].partition_point(|&x| x == edge);
        if count % 2 == 1 {
            if let Some(from) = start.take() {
                ranges.push(from..edge);
            } else {
                start = Some(edge);
            }
        }
        i += count;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paragraph::{NativeParagraph, ParagraphMetrics};
    use std::rc::Rc;

    // Two visual runs for "aאב". Coordinates come from the native provider's
    // per-grapheme boxes and hit tests, without a Parley layout.
    struct Native;
    const CELLS: [(usize, usize, f32, bool); 3] =
        [(0, 1, 0., false), (1, 3, 20., true), (3, 5, 10., true)];
    impl NativeParagraph for Native {
        fn metrics(&self) -> ParagraphMetrics {
            ParagraphMetrics {
                width: 30.,
                height: 12.,
                ..Default::default()
            }
        }
        fn hit_test(&self, x: f32, _: f32) -> usize {
            let (a, b, left, rtl) = CELLS
                .iter()
                .copied()
                .find(|c| x >= c.2 && x < c.2 + 10.)
                .unwrap();
            if (x < left + 5.) != rtl { a } else { b }
        }
        fn selection_rects(&self, range: Range<usize>) -> Vec<[f32; 4]> {
            CELLS
                .iter()
                .filter(|(a, b, ..)| *a >= range.start && *b <= range.end)
                .map(|(.., left, _)| [*left, 0., *left + 10., 12.])
                .collect()
        }
    }

    #[test]
    fn native_carets_retain_distinct_edges_at_one_bidi_offset() {
        let p = ParagraphLayout::Native(Rc::new(Native));
        let map = VisualCarets::new(&p, "aאב");
        let left = VisualCaret::upstream(1);
        let right = VisualCaret::downstream(1);
        assert_eq!(map.caret_rect(left).unwrap()[0], 10.);
        assert_eq!(map.caret_rect(right).unwrap()[0], 30.);
        let (next, r) = map.step(left, true).unwrap();
        assert_eq!(
            next,
            VisualCaret {
                byte: 3,
                upstream: false
            }
        );
        assert_eq!(r, 3..5);
        assert_eq!(map.step(next, true).unwrap().0, right);
    }
}
