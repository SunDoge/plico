mod overview;
pub use overview::{EditorViewport, ViewportSnapshot};
mod ime;
mod visible_lines;
use crate::{
    CodeEditorState,
    diff::background::ComparisonService,
    document::Document,
    projection::{self, EditorProjection, VisibleLine},
};
use floem_editor_core::{buffer::rope_text::RopeText, editor::EditType};
use kurbo::{Affine, Rect};
use parley::{Affinity, Cursor, Layout, Selection};
use peniko::{Color, Fill};
use plico_renderer::preedit::{PreeditSpan, PreeditStyle};
use plico_renderer::{
    ImeEvent, KeyPhase, PaintContext, Point, PointerButton, PointerPhase, TextContext, UiEvent,
    WakeCallback, Widget, WidgetChanges, WidgetEventResult, WidgetGeometry,
    style::TextAlign,
    text::{TextRun, layout_text_styled},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock},
};
use syntect::{easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet};

const FONT: f32 = 14.;
const LINE: f32 = 23.;
const GUTTER: f32 = 60.;
const TOP: f32 = 8.;
// Initial highlighter is deliberately bounded; text editing remains available above this size.
const HIGHLIGHT_LIMIT: usize = 256 * 1024;
static SYNTAX: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

use visible_lines::VisibleLines;
/// Native code surface. Mount with `plico_tree::widgets::hosted`.
/// Single cursor, no soft wrapping; Parley owns all visual hit testing.
pub struct CodeEditor {
    overview: overview::Overview,
    state: CodeEditorState,
    extension: String,
    family: Arc<str>,
    size: [f32; 2],
    scroll: [f32; 2],
    lines: VisibleLines,
    styles: Vec<Arc<[TextRun]>>,
    highlighted_revision: Option<u64>,
    cache: Option<(u64, usize, String, usize, usize)>,
    preedit: String,
    preedit_spans: Vec<PreeditSpan>,
    preedit_cursor: usize,
    preedit_anchor: usize,
    focused: bool,
    dragging: bool,
    reveal: bool,
    preferred_x: Option<f32>,
    pending_vertical: Option<(usize, f32, bool)>,
    caret: [f32; 4],
    projection: Option<EditorProjection>,
    comparisons: Option<ComparisonService>,
    projected: Vec<ProjectedLine>,
    window_origin: [f32; 2],
    projected_caret: bool,
    affinity: Option<(usize, Affinity)>,
    navigation: Option<Navigation>,
    projected_viewport: Option<(bool, f32)>,
}

struct Navigation {
    revision: u64,
    width: Option<f32>,
    lines: BTreeMap<usize, Arc<projection::TextLayout>>,
}

struct ProjectedLine {
    cell: VisibleLine,
    position: [f32; 2],
    bytes: std::ops::Range<usize>,
    layout: Arc<Layout<[u8; 4]>>,
    preedit: Option<std::ops::Range<usize>>,
}
impl CodeEditor {
    pub fn new(state: CodeEditorState) -> Self {
        Self {
            overview: Default::default(),
            state,
            extension: "rs".into(),
            family: Arc::from("monospace"),
            size: [0.; 2],
            scroll: [0.; 2],
            lines: VisibleLines::default(),
            styles: Vec::new(),
            highlighted_revision: None,
            cache: None,
            preedit: String::new(),
            preedit_spans: Vec::new(),
            preedit_cursor: 0,
            preedit_anchor: 0,
            focused: false,
            dragging: false,
            reveal: true,
            preferred_x: None,
            pending_vertical: None,
            caret: [0.; 4],
            projection: None,
            comparisons: None,
            projected: Vec::new(),
            window_origin: [0.; 2],
            projected_caret: false,
            affinity: None,
            navigation: None,
            projected_viewport: None,
        }
    }
    pub(crate) fn projected(
        state: CodeEditorState,
        projection: EditorProjection,
        comparisons: ComparisonService,
    ) -> Self {
        let mut editor = Self::new(state);
        editor.projection = Some(projection);
        editor.comparisons = Some(comparisons);
        editor
    }
    pub fn language(mut self, extension: &str) -> Self {
        self.extension = extension.into();
        self
    }
    pub fn state(&self) -> CodeEditorState {
        self.state.clone()
    }
    pub fn scroll_offset(&self) -> [f32; 2] {
        self.scroll
    }
    fn shape(
        tcx: &mut TextContext,
        text: Arc<str>,
        runs: Arc<[TextRun]>,
        family: &Arc<str>,
        color: [u8; 4],
    ) -> Arc<Layout<[u8; 4]>> {
        layout_text_styled(
            tcx,
            text,
            FONT,
            400.,
            false,
            Some((LINE, false)),
            TextAlign::Start,
            color,
            runs,
            Some(family),
            None,
        )
    }
    fn highlight(&mut self, d: &Document) {
        if self.highlighted_revision == Some(d.revision) {
            return;
        }
        self.styles.clear();
        if d.buffer.len() <= HIGHLIGHT_LIMIT {
            let syntax = SYNTAX
                .find_syntax_by_extension(&self.extension)
                .unwrap_or_else(|| SYNTAX.find_syntax_plain_text());
            let mut highlighter = HighlightLines::new(syntax, &THEMES.themes["base16-ocean.dark"]);
            for number in 0..=d.buffer.last_line() {
                let line = d.buffer.line_content(number);
                let mut start = 0;
                let runs = highlighter
                    .highlight_line(&line, &SYNTAX)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(style, part)| {
                        let end = start + part.len();
                        let limit = line.trim_end_matches(['\r', '\n']).len();
                        let range = start.min(limit)..end.min(limit);
                        start = end;
                        TextRun {
                            range,
                            font_size: FONT,
                            font_weight: 400.,
                            font_italic: false,
                            line_height: Some((LINE, false)),
                            strikethrough: false,
                            color: [
                                style.foreground.r,
                                style.foreground.g,
                                style.foreground.b,
                                255,
                            ],
                        }
                    })
                    .collect::<Vec<_>>();
                self.styles.push(runs.into());
            }
        }
        self.highlighted_revision = Some(d.revision);
    }
    fn refresh(&mut self, tcx: &mut TextContext) {
        if let Some(projection) = &self.projection {
            let visible = projection.0.lock().unwrap().lines.clone();
            self.refresh_projected(tcx, visible);
            return;
        }
        let state = self.state.clone();
        let mut d = state.0.lock().unwrap();
        if self.highlighted_revision != Some(d.revision) {
            self.reveal = true;
        }
        self.highlight(&d);
        self.take_scroll();
        // Composition is a temporary projection; committed text and undo stay untouched.
        let preview = if self.preedit.is_empty() {
            None
        } else {
            let mut rope = d.buffer.text().clone();
            rope.edit(d.range(), self.preedit.as_str());
            Some(floem_editor_core::buffer::Buffer::new(rope))
        };
        let buffer = preview.as_ref().unwrap_or(&d.buffer);
        let mut head = if preview.is_some() {
            d.range().start + self.preedit_cursor
        } else {
            d.head
        };
        let rows = ((self.size[1] - TOP * 2.) / LINE).floor().max(1.) as usize;
        if self.reveal {
            let row = buffer.line_of_offset(head);
            let first = (self.scroll[1] / LINE).floor() as usize;
            if row < first {
                self.scroll[1] = row as f32 * LINE;
            } else if row >= first + rows {
                self.scroll[1] = (row + 1 - rows) as f32 * LINE;
            }
        }
        self.scroll[1] = self.scroll[1].clamp(
            0.,
            ((buffer.last_line() + 1) as f32 * LINE + TOP * 2. - self.size[1]).max(0.),
        );
        let first = (self.scroll[1] / LINE).floor() as usize;
        let (anchor_key, head_key) = if self.preedit.is_empty() {
            (0, 0)
        } else {
            (d.anchor, d.head)
        };
        let key = (
            d.generation,
            first,
            self.preedit.clone(),
            anchor_key,
            head_key,
        );
        let count = (rows + 2).min(buffer.last_line().saturating_sub(first) + 1);
        if self.cache.as_ref() != Some(&key) || !self.lines.matches(tcx, count) {
            let styles = if self.preedit.is_empty() {
                &self.styles[..]
            } else {
                &[]
            };
            self.lines.refresh(
                tcx,
                buffer,
                first..first + count,
                styles,
                if preview.is_none() { &d.semantic } else { &[] },
                &self.family,
            );
            self.cache = Some(key);
        }
        if let Some((target, x, shift)) = self.pending_vertical.take()
            && let Some(line) = self.lines.iter().find(|line| line.number == target)
        {
            let offset = Cursor::from_point(&line.layout, x, LINE / 2.)
                .index()
                .min(line.end - line.start);
            head = line.start + offset;
            let anchor = if shift { d.anchor } else { head };
            d.select(anchor, head);
            self.reveal = true;
        }
        if let Some(line) = self.lines.iter().find(|l| head >= l.start && head <= l.end) {
            let index = head - line.start;
            let c = Cursor::from_byte_index(&line.layout, index, Affinity::Downstream)
                .geometry(&line.layout, 1.);
            if self.reveal {
                let width = (self.size[0] - self.map_width() - GUTTER - 12.).max(1.);
                if c.x0 < self.scroll[0] as f64 {
                    self.scroll[0] = c.x0.max(0.) as f32;
                }
                if c.x1 > (self.scroll[0] + width) as f64 {
                    self.scroll[0] = (c.x1 as f32 - width).max(0.);
                }
            }
            let x = GUTTER - self.scroll[0];
            let y = TOP + line.number as f32 * LINE - self.scroll[1];
            self.caret = [
                c.x0 as f32 + x,
                c.y0 as f32 + y,
                c.x1 as f32 + x,
                c.y1 as f32 + y,
            ];
        }
        self.refresh_overview(tcx, &mut d);
        self.reveal = false;
    }

    fn refresh_projected(&mut self, tcx: &mut TextContext, visible: Vec<VisibleLine>) {
        self.scroll[0] = visible.first().map_or(0., |line| line.horizontal);
        self.projected.clear();
        self.projected_caret = false;
        let d = self.state.0.lock().unwrap();
        let range = d.range();
        let (anchor, head) = if self.preedit.is_empty() {
            (0, 0)
        } else {
            (d.anchor, d.head)
        };
        self.cache = Some((d.revision, 0, self.preedit.clone(), anchor, head));
        for cell in visible {
            if cell.number > d.buffer.last_line() {
                continue;
            }
            let start = d.buffer.offset_of_line(cell.number);
            let content = d.buffer.line_content(cell.number);
            let content = content.trim_end_matches(['\r', '\n']);
            let end = start + content.len();
            let mut value = content.to_owned();
            let preedit = if !self.preedit.is_empty() && (start..=end).contains(&range.start) {
                let local = range.start - start..range.end.min(end) - start;
                value.replace_range(local.clone(), &self.preedit);
                Some(local.start..local.start + self.preedit.len())
            } else {
                None
            };
            let layout = layout_text_styled(
                tcx,
                Arc::from(value),
                f32::from(projection::FONT),
                400.,
                false,
                None,
                TextAlign::Start,
                projection::rgba(cell.foreground),
                Arc::from([]),
                Some(&self.family),
                cell.wrap.then_some(cell.size[0]),
            );
            let position = [
                cell.origin[0] - self.window_origin[0] - cell.horizontal,
                cell.origin[1] - self.window_origin[1]
                    + (cell.size[1] - layout.height()).max(0.) * 0.5,
            ];
            let caret = if let Some(preedit) = &preedit {
                Some(preedit.start + self.preedit_cursor)
            } else if self.preedit.is_empty() && (start..=end).contains(&d.head) {
                Some(d.head - start)
            } else {
                None
            };
            if let Some(caret) = caret {
                let affinity = if preedit.is_some() {
                    Affinity::Downstream
                } else {
                    self.affinity_at(d.head)
                };
                let geometry =
                    Cursor::from_byte_index(&layout, caret, affinity).geometry(&layout, 1.);
                self.caret = [
                    geometry.x0 as f32 + position[0],
                    geometry.y0 as f32 + position[1],
                    geometry.x1 as f32 + position[0],
                    geometry.y1 as f32 + position[1],
                ];
                self.projected_caret = true;
            }
            self.projected.push(ProjectedLine {
                cell,
                position,
                bytes: start..end,
                layout,
                preedit,
            });
        }
    }

    fn follow_projected_caret(&mut self) -> bool {
        let Some(projection) = &self.projection else {
            return false;
        };
        if !self.projected_caret {
            return false;
        }
        let d = self.state.0.lock().unwrap();
        let number = d.buffer.line_of_offset(if self.preedit.is_empty() {
            d.head
        } else {
            d.range().start
        });
        let Some(line) = self
            .projected
            .iter()
            .find(|line| line.cell.number == number)
        else {
            return false;
        };
        self.reveal = false;
        if line.cell.wrap {
            return false;
        }
        let width = line.cell.size[0];
        let margin = (f32::from(projection::FONT) * 1.2).min(width * 0.25);
        let caret_x = self.caret[0] - line.position[0];
        let anchor_x =
            if self.preedit.is_empty() && (line.bytes.start..=line.bytes.end).contains(&d.anchor) {
                Cursor::from_byte_index(
                    &line.layout,
                    d.anchor - line.bytes.start,
                    Affinity::Downstream,
                )
                .geometry(&line.layout, 0.)
                .x0 as f32
            } else {
                caret_x
            };
        let (start, end) = if (anchor_x - caret_x).abs() + margin * 2. <= width {
            (anchor_x.min(caret_x), anchor_x.max(caret_x))
        } else {
            (caret_x, caret_x)
        };
        let current = line.cell.horizontal;
        let extent = self
            .projected
            .iter()
            .map(|line| line.layout.full_width())
            .fold(0., f32::max);
        let offset = if start - margin < current {
            (start - margin).max(0.)
        } else if end + margin > current + width {
            end + margin - width
        } else {
            current
        }
        .min((extent + projection::SIDEWAYS_END_PADDING - width).max(0.));
        if offset != current {
            projection.0.lock().unwrap().horizontal_request = Some(offset);
        }
        offset != current
    }

    fn hit_projected(&self, point: Point) -> Option<(usize, Affinity)> {
        let window_y = point.y + f64::from(self.window_origin[1]);
        let line = self.projected.iter().min_by(|a, b| {
            let distance = |line: &ProjectedLine| {
                let [_, top, _, bottom] = line.cell.bounds.map(f64::from);
                (top - window_y).max(window_y - bottom).max(0.)
            };
            distance(a).total_cmp(&distance(b))
        })?;
        let cursor = Cursor::from_point(
            &line.layout,
            point.x as f32 - line.position[0],
            point.y as f32 - line.position[1],
        );
        let offset = cursor.index();
        let offset = if let Some(preedit) = &line.preedit {
            let original = self.state.0.lock().unwrap().range();
            if offset < preedit.start {
                offset
            } else if offset < preedit.end {
                preedit.start
            } else {
                offset - preedit.len() + original.len()
            }
        } else {
            offset
        };
        Some((
            (line.bytes.start + offset).min(line.bytes.end),
            cursor.affinity(),
        ))
    }

    fn affinity_at(&self, head: usize) -> Affinity {
        self.affinity
            .filter(|(offset, _)| *offset == head)
            .map_or(Affinity::Downstream, |(_, affinity)| affinity)
    }

    fn page_rows(&self) -> usize {
        let height = self
            .projected
            .iter()
            .find_map(|line| {
                (line.layout.len() > 1).then(|| line.layout.height() / line.layout.len() as f32)
            })
            .unwrap_or(projection::LEADING);
        ((self.size[1] / height.max(1.)) as usize)
            .saturating_sub(2)
            .max(1)
    }

    fn prepare_navigation(&mut self, tcx: &mut TextContext) {
        if !self.focused || self.projection.is_none() || !self.preedit.is_empty() {
            return;
        }
        let Some(cell) = self.projected.first().map(|line| line.cell) else {
            return;
        };
        let d = self.state.0.lock().unwrap();
        let page = self.page_rows();
        // Shape at most one page beyond the caret so Page Up/Down can cross the viewport.
        let ranges = [d.head, d.anchor].map(|offset| {
            let line = d.buffer.line_of_offset(offset);
            line.saturating_sub(page)..(line + page + 1).min(d.buffer.last_line() + 1)
        });
        let width = cell.wrap.then_some(cell.size[0]);
        if self.navigation.as_ref().is_some_and(|nav| {
            nav.revision == d.revision
                && nav.width == width
                && ranges
                    .iter()
                    .all(|range| range.clone().all(|line| nav.lines.contains_key(&line)))
        }) {
            return;
        }
        let previous = self
            .navigation
            .take()
            .filter(|nav| nav.revision == d.revision && nav.width == width);
        let mut lines = BTreeMap::new();
        for number in ranges.into_iter().flatten() {
            lines.entry(number).or_insert_with(|| {
                if let Some(layout) = previous.as_ref().and_then(|nav| nav.lines.get(&number)) {
                    return layout.clone();
                }
                if let Some(line) = self
                    .projected
                    .iter()
                    .find(|line| line.cell.number == number)
                {
                    return line.layout.clone();
                }
                let content = d.buffer.line_content(number);
                layout_text_styled(
                    tcx,
                    Arc::from(content.trim_end_matches(['\r', '\n'])),
                    f32::from(projection::FONT),
                    400.,
                    false,
                    None,
                    TextAlign::Start,
                    projection::rgba(cell.foreground),
                    Arc::from([]),
                    Some(&self.family),
                    width,
                )
            });
        }
        self.navigation = Some(Navigation {
            revision: d.revision,
            width,
            lines,
        });
    }

    fn navigation_layout(&self, number: usize, revision: u64) -> Option<&projection::TextLayout> {
        self.projected
            .iter()
            .find(|line| line.cell.number == number)
            .map(|line| line.layout.as_ref())
            .or_else(|| {
                let nav = self
                    .navigation
                    .as_ref()
                    .filter(|nav| nav.revision == revision)?;
                nav.lines.get(&number).map(Arc::as_ref)
            })
    }

    fn project_vertical(&mut self, down: bool, amount: usize, shift: bool) {
        let d = self.state.0.lock().unwrap();
        let from = if shift {
            d.head
        } else if down {
            d.range().end
        } else {
            d.range().start
        };
        let number = d.buffer.line_of_offset(from);
        let start = d.buffer.offset_of_line(number);
        let mut target = number;
        let (mut row, current_x) =
            self.navigation_layout(number, d.revision)
                .map_or((0, 0.), |layout| {
                    let cursor =
                        Cursor::from_byte_index(layout, from - start, self.affinity_at(from));
                    (
                        projection::visual_row(layout, cursor),
                        cursor.geometry(layout, 0.).x0 as f32,
                    )
                });
        let x = self.preferred_x.unwrap_or(current_x);
        let mut edge = None;
        for _ in 0..amount {
            let rows = self
                .navigation_layout(target, d.revision)
                .map_or(1, |layout| layout.len().max(1));
            if down && row + 1 < rows {
                row += 1;
            } else if !down && row > 0 {
                row -= 1;
            } else if down && target < d.buffer.last_line() {
                target += 1;
                row = 0;
            } else if !down && target > 0 {
                target -= 1;
                row = self
                    .navigation_layout(target, d.revision)
                    .map_or(0, |layout| layout.len().saturating_sub(1));
            } else {
                edge = Some(if down { d.buffer.len() } else { 0 });
                break;
            }
        }
        let start = d.buffer.offset_of_line(target);
        let end = d.buffer.line_end_offset(target, true);
        let (offset, affinity) = if let Some(edge) = edge {
            (edge, Affinity::Downstream)
        } else if let Some(layout) = self.navigation_layout(target, d.revision) {
            let cursor = projection::at_column(layout, row, x);
            ((start + cursor.index()).min(end), cursor.affinity())
        } else {
            let column = from - d.buffer.offset_of_line(number);
            let content = d.buffer.line_content(target);
            let mut column = column.min(end - start);
            while !content.is_char_boundary(column) {
                column -= 1;
            }
            (start + column, Affinity::Downstream)
        };
        drop(d);
        self.move_to(offset, shift);
        self.affinity = Some((offset, affinity));
        self.preferred_x = Some(x);
    }

    fn projected_reveal(&self, edited: bool) -> projection::RevealCaret {
        let d = self.state.0.lock().unwrap();
        let number = d.buffer.line_of_offset(d.head);
        let region = self
            .projected
            .iter()
            .find(|line| line.cell.number == number)
            .map(|line| {
                let offset = d.head.saturating_sub(d.buffer.offset_of_line(number));
                let y = line.position[1] + self.window_origin[1] - line.cell.row_top;
                let caret = Cursor::from_byte_index(&line.layout, offset, self.affinity_at(d.head))
                    .geometry(&line.layout, 0.);
                (y + caret.y0 as f32)..(y + caret.y1 as f32)
            })
            .or_else(|| {
                if edited {
                    return None;
                }
                let layout = self.navigation_layout(number, d.revision)?;
                let offset = d.head - d.buffer.offset_of_line(number);
                let caret = Cursor::from_byte_index(layout, offset, self.affinity_at(d.head))
                    .geometry(layout, 0.);
                Some(caret.y0 as f32..caret.y1 as f32)
            });
        projection::RevealCaret { number, region }
    }

    fn paint_projected(&self, cx: &mut PaintContext<'_>) {
        if !self.focused {
            return;
        }
        let range = self.state.0.lock().unwrap().range();
        for line in &self.projected {
            let [x, y] = line.position.map(f64::from);
            let [left, top, right, bottom] = line.cell.bounds;
            let bounds = Rect::new(
                f64::from(left - self.window_origin[0]),
                f64::from(top - self.window_origin[1]),
                f64::from(right - self.window_origin[0]),
                f64::from(bottom - self.window_origin[1]),
            );
            let [x0, y0, x1, y1] = self.caret.map(f64::from);
            let caret_here = self.projected_caret && bounds.y0 <= y0 && y0 < bounds.y1;
            let start = range.start.max(line.bytes.start);
            let end = range.end.min(line.bytes.end);
            let selected = self.preedit.is_empty() && start < end;
            if !caret_here && !selected && line.preedit.is_none() {
                continue;
            }
            let [red, green, blue, _] = projection::rgba(line.cell.accent);
            let accent = Color::from_rgb8(red, green, blue);
            cx.scene_mut().push_clip_layer(Affine::IDENTITY, &bounds);
            if let Some(preedit) = &line.preedit {
                let [r, g, b, _] = projection::rgba(line.cell.background);
                cx.scene_mut().fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    Color::from_rgb8(r, g, b),
                    None,
                    &bounds,
                );
                let mut decorate = |range: std::ops::Range<usize>, style: PreeditStyle| {
                    let start =
                        Cursor::from_byte_index(&line.layout, range.start, Affinity::Downstream);
                    let end =
                        Cursor::from_byte_index(&line.layout, range.end, Affinity::Downstream);
                    for (bounds, _) in Selection::new(start, end).geometry(&line.layout) {
                        let rect = Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y1 - 1.);
                        style.paint(cx.scene_mut(), rect, Affine::translate((x, y)), accent);
                    }
                };
                if self.preedit_spans.is_empty() {
                    decorate(preedit.clone(), PreeditStyle::Default);
                } else {
                    for span in &self.preedit_spans {
                        decorate(
                            preedit.start + span.range.start..preedit.start + span.range.end,
                            span.style,
                        );
                    }
                }
                cx.draw_text_layout(&line.layout, [x, y]);
            } else if selected {
                let a = Cursor::from_byte_index(
                    &line.layout,
                    start - line.bytes.start,
                    Affinity::Downstream,
                );
                let b = Cursor::from_byte_index(
                    &line.layout,
                    end - line.bytes.start,
                    Affinity::Downstream,
                );
                for (rect, _) in Selection::new(a, b).geometry(&line.layout) {
                    cx.scene_mut().fill(
                        Fill::NonZero,
                        Affine::translate((x, y)),
                        Color::from_rgba8(red, green, blue, 64),
                        None,
                        &Rect::new(rect.x0, rect.y0, rect.x1, rect.y1),
                    );
                }
            }
            if caret_here {
                cx.scene_mut().fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    accent,
                    None,
                    &Rect::new(x0, y0, x1, y1),
                );
            }
            cx.scene_mut().pop_layer();
        }
    }
    fn hit(&self, point: Point) -> Option<(usize, Affinity)> {
        if self.projection.is_some() {
            return self.hit_projected(point);
        }
        let row = ((point.y as f32 - TOP + self.scroll[1]).max(0.) / LINE).floor() as usize;
        let line = self.lines.iter().min_by_key(|l| l.number.abs_diff(row))?;
        let cursor = Cursor::from_point(
            &line.layout,
            point.x as f32 - GUTTER + self.scroll[0],
            LINE / 2.,
        );
        let offset = cursor.index().min(line.text.len());
        let projected = (line.start + offset).min(line.end);
        if self.preedit.is_empty() {
            Some((projected, cursor.affinity()))
        } else {
            let d = self.state.0.lock().unwrap();
            let range = d.range();
            Some((
                if projected <= range.start {
                    projected
                } else if projected < range.start + self.preedit.len() {
                    range.start
                } else {
                    projected - self.preedit.len() + range.len()
                },
                cursor.affinity(),
            ))
        }
    }
    fn changed(&mut self) {
        self.reveal = true;
        self.preferred_x = None;
        self.affinity = None;
    }
    fn move_to(&mut self, position: usize, shift: bool) {
        let mut d = self.state.0.lock().unwrap();
        let anchor = if shift { d.anchor } else { position };
        d.select(anchor, position);
        drop(d);
        self.reveal = true;
        self.affinity = None;
    }
    fn key(&mut self, key: &str, shift: bool, primary: bool) -> WidgetEventResult {
        if !self.preedit.is_empty() {
            return WidgetEventResult::IGNORED;
        }
        if primary {
            let changed = match key.to_ascii_lowercase().as_str() {
                "a" => {
                    let mut d = self.state.0.lock().unwrap();
                    let end = d.buffer.len();
                    d.select(0, end);
                    false
                }
                "z" => {
                    let changed = if shift {
                        self.state.redo()
                    } else {
                        self.state.undo()
                    };
                    self.changed();
                    changed
                }
                "y" => {
                    let changed = self.state.redo();
                    self.changed();
                    changed
                }
                "c" => return WidgetEventResult::copy(self.state.selected_text()),
                "x" => {
                    let text = self.state.selected_text();
                    self.state.0.lock().unwrap().insert("", EditType::Cut);
                    self.changed();
                    return WidgetEventResult::copy_with_value_change(text);
                }
                "v" => return WidgetEventResult::paste(),
                _ => return WidgetEventResult::IGNORED,
            };
            return edit_key_result(changed);
        }
        let changed = match key {
            "Backspace" | "Delete" => {
                let changed = self.state.0.lock().unwrap().delete(key == "Backspace");
                self.changed();
                changed
            }
            "Enter" => {
                self.state
                    .0
                    .lock()
                    .unwrap()
                    .insert("\n", EditType::InsertNewline);
                self.changed();
                true
            }
            "Tab" if !shift => {
                self.state
                    .0
                    .lock()
                    .unwrap()
                    .insert("    ", EditType::Indent);
                self.changed();
                true
            }
            "ArrowLeft" | "ArrowRight" | "Home" | "End" => {
                let d = self.state.0.lock().unwrap();
                if self.projection.is_some() && matches!(key, "Home" | "End") {
                    let row = d.buffer.line_of_offset(d.head);
                    if let Some(layout) = self.navigation_layout(row, d.revision) {
                        let start = d.buffer.offset_of_line(row);
                        let cursor = Cursor::from_byte_index(
                            layout,
                            d.head - start,
                            self.affinity_at(d.head),
                        );
                        let content = d.buffer.line_content(row);
                        let target =
                            projection::row_boundary(layout, &content, cursor, key == "End");
                        drop(d);
                        let offset = start + target.index();
                        self.move_to(offset, shift);
                        self.affinity = Some((offset, target.affinity()));
                        self.preferred_x = None;
                        return edit_key_result(false);
                    }
                }
                let pos = match key {
                    "Home" => d.buffer.offset_of_line(d.buffer.line_of_offset(d.head)),
                    "End" => d
                        .buffer
                        .line_end_offset(d.buffer.line_of_offset(d.head), true),
                    "ArrowLeft" if !shift && !d.range().is_empty() => d.range().start,
                    "ArrowRight" if !shift && !d.range().is_empty() => d.range().end,
                    "ArrowLeft" => d.buffer.prev_grapheme_offset(d.head, 1, 0),
                    _ => d.buffer.next_grapheme_offset(d.head, 1, d.buffer.len()),
                };
                drop(d);
                self.move_to(pos, shift);
                self.preferred_x = None;
                false
            }
            "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown" => {
                let down = matches!(key, "ArrowDown" | "PageDown");
                if self.projection.is_some() {
                    let amount = if key.starts_with("Page") {
                        self.page_rows()
                    } else {
                        1
                    };
                    self.project_vertical(down, amount, shift);
                    return edit_key_result(false);
                }
                let d = self.state.0.lock().unwrap();
                let row = d.buffer.line_of_offset(d.head);
                drop(d);
                let amount = if key.starts_with("Page") {
                    (self.size[1] / LINE).floor().max(1.) as usize
                } else {
                    1
                };
                let d = self.state.0.lock().unwrap();
                let target = if down {
                    (row + amount).min(d.buffer.last_line())
                } else {
                    row.saturating_sub(amount)
                };
                drop(d);
                let x = *self
                    .preferred_x
                    .get_or_insert(self.caret[0] - GUTTER + self.scroll[0]);
                // Offscreen vertical movement is completed after the target line is shaped.
                if let Some(line) = self.lines.iter().find(|l| l.number == target) {
                    let offset = Cursor::from_point(&line.layout, x, LINE / 2.)
                        .index()
                        .min(line.end - line.start);
                    self.move_to(line.start + offset, shift);
                } else {
                    self.pending_vertical = Some((target, x, shift));
                    self.scroll[1] = target as f32 * LINE;
                    self.reveal = false;
                    self.cache = None;
                }
                false
            }
            _ => return WidgetEventResult::IGNORED,
        };
        edit_key_result(changed)
    }
}

fn edit_key_result(changed: bool) -> WidgetEventResult {
    if changed {
        WidgetEventResult::value_changed_consuming_key_text()
    } else {
        WidgetEventResult::handled_consuming_key_text()
    }
}
impl Widget for CodeEditor {
    fn set_wake_callback(&mut self, wake: WakeCallback) {
        if let Some(comparisons) = &self.comparisons {
            comparisons.set_wake_callback(wake);
        }
    }

    fn poll_async_changes(&mut self) -> WidgetChanges {
        if self.overview_changed() {
            return WidgetChanges::REDRAW;
        }
        if self
            .comparisons
            .as_ref()
            .is_some_and(ComparisonService::poll)
        {
            WidgetChanges::LAYOUT | WidgetChanges::HOST_VIEW
        } else {
            WidgetChanges::empty()
        }
    }

    fn layout_changed(&mut self, geometry: WidgetGeometry) {
        self.window_origin = [
            geometry.local_to_window[4] as f32,
            geometry.local_to_window[5] as f32,
        ];
        if self.size != geometry.content_size {
            self.size = geometry.content_size;
            self.cache = None;
            self.reveal |= self.projection.is_some();
        }
    }
    fn layout_feedback(&mut self, tcx: &mut TextContext) -> WidgetChanges {
        if !self.focused {
            return WidgetChanges::empty();
        }
        let Some(projection) = &self.projection else {
            return WidgetChanges::empty();
        };
        let visible = {
            let projection = projection.0.lock().unwrap();
            let viewport = projection
                .lines
                .first()
                .map(|line| (line.wrap, line.size[0]));
            if self.projected_viewport != viewport {
                self.projected_viewport = viewport;
                self.reveal = true;
            }
            if !self.reveal {
                return WidgetChanges::empty();
            }
            projection.lines.clone()
        };
        self.refresh_projected(tcx, visible);
        if self.follow_projected_caret() {
            WidgetChanges::LAYOUT
        } else {
            WidgetChanges::empty()
        }
    }
    fn prepare_for_event(&mut self, tcx: &mut TextContext) -> WidgetChanges {
        self.refresh(tcx);
        self.prepare_navigation(tcx);
        WidgetChanges::empty()
    }
    fn focus_changed(&mut self, focused: bool) -> WidgetChanges {
        self.focused = focused;
        if let Some(projection) = &self.projection {
            projection.0.lock().unwrap().focused = focused;
        }
        if !focused {
            self.preedit.clear();
            self.preedit_cursor = 0;
            self.dragging = false;
        }
        WidgetChanges::REDRAW
    }
    fn paint(&mut self, cx: &mut PaintContext<'_>) {
        self.size = cx.size();
        self.refresh(cx.text());
        if self.projection.is_some() {
            self.paint_projected(cx);
            return;
        }
        let rect = Rect::new(0., 0., self.size[0] as f64, self.size[1] as f64);
        cx.scene_mut().fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(24, 29, 39),
            None,
            &rect,
        );
        let state = self.state.clone();
        let d = state.0.lock().unwrap();
        let range = d.range();
        // Keep code, selections and horizontal scrolling out of the fixed gutter.
        cx.scene_mut().push_clip_layer(
            Affine::IDENTITY,
            &Rect::new(GUTTER as f64, 0., rect.x1, rect.y1),
        );
        for line in &self.lines {
            let y = TOP + line.number as f32 * LINE - self.scroll[1];
            let origin = [(GUTTER - self.scroll[0]) as f64, y as f64];
            let start = range.start.max(line.start);
            let end = range.end.min(line.end);
            if start < end && self.preedit.is_empty() {
                let a =
                    Cursor::from_byte_index(&line.layout, start - line.start, Affinity::Downstream);
                let b =
                    Cursor::from_byte_index(&line.layout, end - line.start, Affinity::Downstream);
                for (r, _) in Selection::new(a, b).geometry(&line.layout) {
                    cx.scene_mut().fill(
                        Fill::NonZero,
                        Affine::translate((origin[0], origin[1])),
                        Color::from_rgb8(53, 74, 108),
                        None,
                        &Rect::new(r.x0, r.y0, r.x1, r.y1),
                    );
                }
            }
            cx.draw_text_layout(&line.layout, origin);
            if !self.preedit.is_empty()
                && d.range().start >= line.start
                && d.range().start <= line.end
            {
                let a = Cursor::from_byte_index(
                    &line.layout,
                    d.range().start - line.start,
                    Affinity::Downstream,
                )
                .geometry(&line.layout, 1.);
                let b = Cursor::from_byte_index(
                    &line.layout,
                    d.range().start - line.start + self.preedit.len(),
                    Affinity::Downstream,
                )
                .geometry(&line.layout, 1.);
                cx.scene_mut().fill(
                    Fill::NonZero,
                    Affine::translate((origin[0], origin[1])),
                    Color::from_rgb8(144, 190, 255),
                    None,
                    &Rect::new(a.x0, a.y1 - 2., b.x0.max(a.x0 + 1.), a.y1 - 1.),
                );
            }
        }
        if self.focused {
            let [x0, y0, x1, y1] = self.caret;
            cx.scene_mut().fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(208, 226, 255),
                None,
                &Rect::new(x0 as f64, y0 as f64, x1 as f64, y1 as f64),
            );
        }
        cx.scene_mut().pop_layer();
        for line in &self.lines {
            let y = TOP + line.number as f32 * LINE - self.scroll[1];
            cx.draw_text_layout(
                &line.number_layout,
                [
                    GUTTER as f64 - 12. - line.number_layout.width() as f64,
                    y as f64,
                ],
            );
        }
        self.paint_overview(cx, &d);
    }

    fn handle_event(&mut self, event: &UiEvent) -> WidgetEventResult {
        if let UiEvent::Pointer(p) = event
            && (p.phase != PointerPhase::Down || p.button == Some(PointerButton::Primary))
            && self.overview_pointer(p.phase, p.position)
        {
            return WidgetEventResult::HANDLED;
        }
        let selection = self.projection.as_ref().map(|_| self.state.selection());
        let result = match event {
            UiEvent::Key(k) if k.phase == KeyPhase::Down => {
                self.key(&k.key, k.modifiers.shift(), k.modifiers.primary_shortcut())
            }
            UiEvent::TextInput(text) if self.preedit.is_empty() => {
                self.state.insert(text);
                self.changed();
                WidgetEventResult::VALUE_CHANGED
            }
            UiEvent::Paste(text) => {
                self.preedit.clear();
                self.preedit_cursor = 0;
                self.state.0.lock().unwrap().insert(text, EditType::Paste);
                self.changed();
                WidgetEventResult::VALUE_CHANGED
            }
            UiEvent::Ime(
                ImeEvent::Preedit { text, cursor } | ImeEvent::StyledPreedit { text, cursor, .. },
            ) => {
                if text.contains(['\r', '\n']) {
                    return WidgetEventResult::IGNORED;
                }
                self.preedit = text.clone();
                self.preedit_spans.clear();
                if let UiEvent::Ime(ImeEvent::StyledPreedit { spans, .. }) = event {
                    self.preedit_spans
                        .extend(spans.iter().filter(|span| span.valid_for(text)).cloned());
                }
                let (anchor, head) = cursor.unwrap_or((text.len(), text.len()));
                self.preedit_anchor = text.floor_char_boundary(anchor.min(text.len()));
                self.preedit_cursor = text.floor_char_boundary(head.min(text.len()));
                self.reveal = true;
                WidgetEventResult::HANDLED
            }
            UiEvent::Ime(ImeEvent::SelectRange(range)) => {
                let mut d = self.state.0.lock().unwrap();
                let rope = d.buffer.text();
                let (a, b) = (
                    ime::boundary(rope, range.start).0,
                    ime::boundary(rope, range.end).0,
                );
                d.select(a, b);
                self.preedit.clear();
                self.reveal = true;
                WidgetEventResult::selection_changed_result()
            }
            UiEvent::Ime(ImeEvent::Commit(text) | ImeEvent::CommitWithSelection { text, .. }) => {
                self.preedit.clear();
                self.preedit_cursor = 0;
                let selection = match event {
                    UiEvent::Ime(ImeEvent::CommitWithSelection { selection, .. }) => {
                        Some(*selection)
                    }
                    _ => None,
                };
                let changed = self.state.0.lock().unwrap().commit_ime(text, selection);
                self.changed();
                if changed {
                    WidgetEventResult::VALUE_CHANGED.with_selection_changed()
                } else {
                    WidgetEventResult::HANDLED.with_selection_changed()
                }
            }
            UiEvent::Ime(ImeEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            }) => {
                self.preedit.clear();
                self.preedit_cursor = 0;
                let mut d = self.state.0.lock().unwrap();
                let mut start = d.head.saturating_sub(*before_bytes);
                let mut end = d.head.saturating_add(*after_bytes).min(d.buffer.len());
                while !d.buffer.text().is_codepoint_boundary(start) {
                    start -= 1;
                }
                while end < d.buffer.len() && !d.buffer.text().is_codepoint_boundary(end) {
                    end += 1;
                }
                d.select(start, end);
                d.insert("", EditType::Other);
                drop(d);
                self.changed();
                WidgetEventResult::VALUE_CHANGED
            }
            UiEvent::Ime(ImeEvent::DeleteRange { offset, length }) => {
                if !self
                    .state
                    .0
                    .lock()
                    .unwrap()
                    .delete_ime_range(*offset, *length)
                {
                    return WidgetEventResult::IGNORED;
                }
                self.preedit.clear();
                self.preedit_cursor = 0;
                self.changed();
                WidgetEventResult::VALUE_CHANGED
            }
            UiEvent::Ime(ImeEvent::Disabled) => {
                self.preedit.clear();
                self.preedit_cursor = 0;
                WidgetEventResult::HANDLED
            }
            UiEvent::Pointer(p)
                if p.phase == PointerPhase::Down && p.button == Some(PointerButton::Primary) =>
            {
                let hit = self.hit(p.position);
                self.preedit.clear();
                self.preedit_cursor = 0;
                self.cache = None;
                if let Some((pos, affinity)) = hit {
                    self.move_to(pos, p.modifiers.shift());
                    self.affinity = Some((pos, affinity));
                }
                self.dragging = true;
                self.preferred_x = None;
                WidgetEventResult::HANDLED
            }
            UiEvent::Pointer(p) if p.phase == PointerPhase::Move && self.dragging => {
                if let Some((pos, affinity)) = self.hit(p.position) {
                    self.move_to(pos, true);
                    self.affinity = Some((pos, affinity));
                }
                WidgetEventResult::HANDLED
            }
            UiEvent::Pointer(p)
                if matches!(
                    p.phase,
                    PointerPhase::Up | PointerPhase::Cancel | PointerPhase::Leave
                ) =>
            {
                self.dragging = false;
                WidgetEventResult::HANDLED
            }
            UiEvent::Wheel(w) => {
                if w.delta_x.is_finite() && w.delta_y.is_finite() {
                    self.scroll[0] = (self.scroll[0] + w.delta_x as f32).max(0.);
                    self.scroll[1] = (self.scroll[1] + w.delta_y as f32).max(0.);
                }
                self.reveal = false;
                WidgetEventResult::HANDLED
            }
            _ => WidgetEventResult::IGNORED,
        };
        if let Some(projection) = &self.projection
            && (result.value_changed() || selection != Some(self.state.selection()))
        {
            if matches!(
                event,
                UiEvent::Key(_) | UiEvent::TextInput(_) | UiEvent::Ime(_) | UiEvent::Paste(_)
            ) {
                let target = self.projected_reveal(result.value_changed());
                projection.0.lock().unwrap().reveal = Some(target);
            }
            return result.with_selection_changed();
        }
        result
    }

    fn pointer_hit_test(&self, point: Point) -> bool {
        self.projection.as_ref().is_none_or(|projection| {
            let point = Point {
                x: point.x + f64::from(self.window_origin[0]),
                y: point.y + f64::from(self.window_origin[1]),
            };
            projection
                .0
                .lock()
                .unwrap()
                .lines
                .iter()
                .any(|line| line.contains(point))
        })
    }

    fn accessibility(&self) -> plico_renderer::WidgetAccessibility {
        plico_renderer::WidgetAccessibility {
            role: Some(plico_renderer::SemanticRole::TextInput),
            label: Some("Code editor".into()),
            multiline: true,
            ..Default::default()
        }
    }

    fn accepts_wheel(&self) -> bool {
        self.projection.is_none()
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn accepts_text_input(&self) -> bool {
        true
    }
    fn ime_cursor_area(&self) -> Option<[f32; 4]> {
        (self.focused && (self.projection.is_none() || self.projected_caret)).then_some(self.caret)
    }
    fn ime_state(&self) -> Option<plico_renderer::WidgetImeState> {
        self.input_method_state()
    }
    fn ime_query_bounds(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        self.query_bounds(range)
    }
    fn ime_bounds_for_range(&self, range: std::ops::Range<usize>) -> Option<[f32; 4]> {
        self.query_bounds(range).map(|result| result.value)
    }
    fn ime_character_index_for_point(&self, point: Point) -> Option<usize> {
        self.query_point(point)
    }
    fn ime_query_text(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<String>> {
        self.query_document(range)
    }
    fn ime_text_for_range(&self, range: std::ops::Range<usize>) -> Option<String> {
        self.query_document(range).map(|result| result.value)
    }
}
