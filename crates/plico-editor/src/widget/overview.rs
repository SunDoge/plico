//! MyGO ui/editor/minimap.go and sticky.go @492277acc, adapted to hosted editors.
use super::*;
use std::{ops::Range, sync::Mutex};

const WIDTH: f32 = 86.;
const STEP: f32 = 3.;
const PAD: f32 = 4.;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct ViewportSnapshot {
    pub offset: [f32; 2],
    pub visible: Range<usize>,
    pub pinned: Vec<usize>,
}
#[derive(Default)]
struct Binding {
    snapshot: ViewportSnapshot,
    requested: Option<usize>,
}
/// One binding per mounted editor, independent of the shared document.
#[derive(Default, Clone)]
pub struct EditorViewport(Arc<Mutex<Binding>>);
impl EditorViewport {
    pub fn snapshot(&self) -> ViewportSnapshot {
        self.0.lock().unwrap().snapshot.clone()
    }
    pub fn scroll_to_line(&self, line: usize) {
        self.0.lock().unwrap().requested = Some(line);
    }
}

#[derive(Default)]
pub(super) struct Overview {
    enabled: bool,
    sticky: bool,
    binding: Option<EditorViewport>,
    pinned: Vec<VisibleLines>,
    key: Option<(u64, usize, usize)>,
    drag: Option<(f32, f32, f32)>,
}

impl CodeEditor {
    pub fn minimap(mut self, enabled: bool) -> Self {
        self.overview.enabled = enabled;
        self
    }
    pub fn sticky_scroll(mut self, enabled: bool) -> Self {
        self.overview.sticky = enabled;
        self
    }
    pub fn viewport(mut self, binding: EditorViewport) -> Self {
        self.overview.binding = Some(binding);
        self
    }
    pub(super) fn map_width(&self) -> f32 {
        if self.overview.enabled && self.size[0] > WIDTH + GUTTER + 80. {
            WIDTH
        } else {
            0.
        }
    }
    pub(super) fn overview_changed(&self) -> bool {
        self.projection.is_none()
            && (self
                .overview
                .binding
                .as_ref()
                .is_some_and(|b| b.0.lock().unwrap().requested.is_some())
                || self
                    .cache
                    .as_ref()
                    .is_some_and(|k| k.0 != self.state.0.lock().unwrap().generation))
    }
    pub(super) fn take_scroll(&mut self) {
        if let Some(b) = &self.overview.binding
            && let Some(n) = b.0.lock().unwrap().requested.take()
        {
            self.scroll[1] = n as f32 * LINE;
            self.reveal = false;
        }
    }
    pub(super) fn refresh_overview(&mut self, tcx: &mut TextContext, d: &mut Document) {
        let o = &mut self.overview;
        if !o.sticky && o.binding.is_none() {
            return;
        }
        let total = d.buffer.last_line() + 1;
        let first = ((self.scroll[1] - TOP).max(0.) / LINE).floor() as usize;
        let end = ((self.scroll[1] + self.size[1] - TOP) / LINE).ceil() as usize;
        let limit = ((self.size[1] / LINE / 3.) as usize).min(5);
        let key = (d.generation, first, limit);
        if o.sticky && self.preedit.is_empty() && first < total {
            if o.key != Some(key) || o.pinned.iter().any(|l| !l.matches(tcx, 1)) {
                let rows = d.index.headers(
                    &d.buffer,
                    first,
                    matches!(self.extension.as_str(), "py" | "yaml" | "yml"),
                    limit,
                );
                o.pinned.resize_with(rows.len(), Default::default);
                for (lines, n) in o.pinned.iter_mut().zip(rows) {
                    lines.refresh(
                        tcx,
                        &d.buffer,
                        n..n + 1,
                        &self.styles,
                        &d.semantic,
                        &self.family,
                    );
                }
                o.key = Some(key);
            }
        } else {
            o.pinned.clear();
            o.key = None;
        }
        if let Some(b) = &o.binding {
            let mut binding = b.0.lock().unwrap();
            let snap = &mut binding.snapshot;
            snap.offset = self.scroll;
            snap.visible = first.min(total)..end.min(total);
            snap.pinned.clear();
            snap.pinned
                .extend(o.pinned.iter().flatten().map(|l| l.number));
        }
    }
    fn map_window(&self, total: usize) -> (usize, usize, f32) {
        let capacity = ((self.size[1] - 2. * PAD) / STEP).max(1.) as usize;
        let range = (total as f32 * LINE + 2. * TOP - self.size[1]).max(1.);
        let start =
            (self.scroll[1] / range * total.saturating_sub(capacity) as f32).round() as usize;
        (start, (start + capacity).min(total), range)
    }
    pub(super) fn overview_pointer(&mut self, phase: PointerPhase, point: Point) -> bool {
        if self.projection.is_some() {
            return false;
        }
        let y = point.y as f32;
        if phase == PointerPhase::Down {
            if self.map_width() > 0. && point.x as f32 >= self.size[0] - WIDTH {
                let total = self.state.0.lock().unwrap().buffer.last_line() + 1;
                let (first, last, range) = self.map_window(total);
                let row = (first as f32 + ((y - PAD) / STEP).floor()).max(0.);
                self.scroll[1] = (row * LINE).min(range);
                let scale = (range / ((last - first) as f32 * STEP).max(1.)).max(LINE / STEP);
                self.overview.drag = Some((y, self.scroll[1], scale));
            } else if y >= 0.
                && let Some(l) = self
                    .overview
                    .pinned
                    .get((y / LINE) as usize)
                    .and_then(|l| l.iter().next())
            {
                self.scroll[1] = l.number as f32 * LINE;
            } else {
                return false;
            }
        } else if let Some((from, offset, scale)) = self.overview.drag {
            if phase == PointerPhase::Move {
                self.scroll[1] = (offset + (y - from) * scale).max(0.);
            } else {
                self.overview.drag = None;
            }
        } else {
            return false;
        }
        self.reveal = false;
        true
    }

    pub(super) fn paint_overview(&self, cx: &mut PaintContext<'_>, d: &Document) {
        let fill = |cx: &mut PaintContext<'_>, rect: Rect, color: Color| {
            cx.scene_mut()
                .fill(Fill::NonZero, Affine::IDENTITY, color, None, &rect)
        };
        let w = self.size[0] as f64;
        let h = self.size[1] as f64;
        let left = w - self.map_width() as f64;
        for (i, l) in self.overview.pinned.iter().flatten().enumerate() {
            let y = i as f64 * LINE as f64;
            let rect = Rect::new(0., y, left, y + LINE as f64);
            fill(cx, rect, Color::from_rgb8(32, 39, 53));
            cx.draw_text_layout(
                &l.number_layout,
                [GUTTER as f64 - 12. - l.number_layout.width() as f64, y],
            );
            cx.scene_mut().push_clip_layer(
                Affine::IDENTITY,
                &Rect::new(GUTTER as f64, y, left, rect.y1),
            );
            cx.draw_text_layout(&l.layout, [(GUTTER - self.scroll[0]) as f64, y]);
            cx.scene_mut().pop_layer();
        }
        if self.map_width() == 0. || h < 8. {
            return;
        }
        let (start, end, _) = self.map_window(d.buffer.last_line() + 1);
        fill(cx, Rect::new(left, 0., w, h), Color::from_rgb8(21, 26, 35));
        for n in start..end {
            let y = PAD as f64 + (n - start) as f64 * STEP as f64;
            let line = d.buffer.line_content(n);
            let mut x = left + 5.;
            let mut span = None;
            let mut styles = self
                .styles
                .get(n)
                .into_iter()
                .flat_map(|s| s.iter())
                .peekable();
            for (i, c) in line.char_indices().take(76).chain([(line.len(), ' ')]) {
                while styles.peek().is_some_and(|r| r.range.end <= i) {
                    styles.next();
                }
                let color = (!c.is_whitespace())
                    .then(|| styles.peek().map_or([160, 170, 190, 255], |r| r.color));
                if color != span.map(|(_, color)| color) {
                    if let Some((begin, [r, g, b, _])) = span {
                        fill(
                            cx,
                            Rect::new(begin, y, x, y + 2.),
                            Color::from_rgba8(r, g, b, 165),
                        );
                    }
                    span = color.map(|c| (x, c));
                }
                x += 1.;
            }
        }
        let y = PAD as f64 + (self.scroll[1] / LINE - start as f32) as f64 * STEP as f64;
        fill(
            cx,
            Rect::new(left, y, w, (y + h * STEP as f64 / LINE as f64).min(h)),
            Color::from_rgba8(167, 193, 232, 48),
        );
    }
}
