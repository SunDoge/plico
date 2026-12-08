use std::{
    ops::Range,
    sync::{Arc, Mutex},
};

use parley::{Affinity, Cursor, Layout};
use plico_renderer::Point;

pub(crate) const FONT: u16 = 16;
pub(crate) const LEADING: f32 = 22.;
pub(crate) const SIDEWAYS_END_PADDING: f32 = FONT as f32 * 2.4;

#[derive(Clone, Default)]
pub(crate) struct EditorProjection(pub Arc<Mutex<Projection>>);

impl std::fmt::Debug for EditorProjection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorProjection").finish_non_exhaustive()
    }
}

impl PartialEq for EditorProjection {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for EditorProjection {}

#[derive(Default)]
pub(crate) struct Projection {
    pub lines: Vec<VisibleLine>,
    pub reveal: Option<RevealCaret>,
    pub horizontal_request: Option<f32>,
    pub focused: bool,
}

pub(crate) struct RevealCaret {
    pub number: usize,
    pub region: Option<Range<f32>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct VisibleLine {
    pub number: usize,
    pub bounds: [f32; 4],
    pub origin: [f32; 2],
    pub size: [f32; 2],
    pub row_top: f32,
    pub background: u32,
    pub foreground: u32,
    pub accent: u32,
    pub wrap: bool,
    pub horizontal: f32,
}

impl VisibleLine {
    pub fn contains(self, point: Point) -> bool {
        let [left, top, right, bottom] = self.bounds.map(f64::from);
        point.x >= left && point.x < right && point.y >= top && point.y < bottom
    }
}

pub(crate) fn rgba(color: u32) -> [u8; 4] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue, 255]
}

pub(crate) type TextLayout = Layout<[u8; 4]>;

pub(crate) fn visual_row(layout: &TextLayout, cursor: Cursor) -> usize {
    let caret = cursor.geometry(layout, 0.);
    let middle = ((caret.y0 + caret.y1) * 0.5) as f32;
    layout
        .lines()
        .position(|line| middle < line.metrics().block_max_coord)
        .unwrap_or_else(|| layout.len().saturating_sub(1))
}

pub(crate) fn at_column(layout: &TextLayout, row: usize, x: f32) -> Cursor {
    let y = layout.get(row).map_or(0., |line| {
        let metrics = line.metrics();
        (metrics.block_min_coord + metrics.block_max_coord) * 0.5
    });
    Cursor::from_point(layout, x, y)
}

pub(crate) fn row_boundary(
    layout: &TextLayout,
    content: &str,
    cursor: Cursor,
    end: bool,
) -> Cursor {
    let row = visual_row(layout, cursor);
    let Some(line) = layout.get(row) else {
        return cursor;
    };
    let range = line.text_range();
    let (index, affinity) = if end {
        let mut end = range.end;
        if row + 1 < layout.len()
            && end > cursor.index()
            && content.as_bytes().get(end - 1) == Some(&b' ')
        {
            end -= 1;
        }
        (end, Affinity::Upstream)
    } else if row > 0 && cursor.index() != range.start {
        (range.start, Affinity::Downstream)
    } else {
        let indent = content
            .bytes()
            .take_while(|byte| matches!(byte, b' ' | b'\t'))
            .count();
        (
            if cursor.index() == indent { 0 } else { indent },
            Affinity::Downstream,
        )
    };
    Cursor::from_byte_index(layout, index, affinity)
}
