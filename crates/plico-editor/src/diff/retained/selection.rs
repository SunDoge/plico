use std::time::Duration;

use kurbo::Rect;
use plico_tree::{
    NodeId, Ui,
    widgets::{DragAreaResponse, DragEnd},
};

use super::super::{DiffSide, DiffState, LineDrag};

#[derive(Default)]
pub(super) struct GutterInput {
    row: usize,
    pointer_y: Option<f64>,
    start: Option<(LineDrag, usize, bool)>,
    reached: [Option<usize>; 2],
    held: bool,
    released: bool,
}

impl GutterInput {
    pub(super) fn viewport(
        ui: &mut Ui<'_>,
        state: &mut DiffState,
        list: Option<NodeId>,
    ) -> (Self, f32) {
        if !state.line_selection || !state.line_numbers {
            state.line_drag = None;
        }
        let (pointer_y, scroll_delta) = drag_scroll(ui, state, list);
        (
            Self {
                pointer_y,
                ..Self::default()
            },
            scroll_delta,
        )
    }

    pub(super) fn row(&mut self, row: usize) {
        self.row = row;
    }

    pub(super) fn observe(
        &mut self,
        side: DiffSide,
        line: usize,
        drag: DragAreaResponse,
        bounds: Option<Rect>,
    ) {
        let owner = LineDrag {
            row: self.row,
            side,
        };
        if let Some(modifiers) = drag.started {
            self.start = Some((owner, line, modifiers.shift()));
        } else if drag.clicked && drag.ended.is_none() {
            self.start = Some((owner, line, false));
        }
        self.held |= drag.pressed;
        self.released |= drag.ended == Some(DragEnd::Released);
        if let (Some(y), Some(rect)) = (self.pointer_y, bounds)
            && rect.y0 <= y
            && y < rect.y1
        {
            self.reached[usize::from(side == DiffSide::New)] = Some(line);
        }
    }

    pub(super) fn apply(self, state: &mut DiffState) -> bool {
        let before = state.selected_lines();
        if let Some((owner, line, extend)) = self.start {
            state.select_line(owner.side, line, extend);
            state.line_drag = state.selected_lines().map(|_| owner);
        }
        if (self.held || self.released)
            && let Some(drag) = state.line_drag
            && let Some(line) = self.reached[usize::from(drag.side == DiffSide::New)]
            && self.start.is_none_or(|(_, origin, _)| origin != line)
        {
            state.extend_line_drag(line);
        }
        if !self.held {
            state.line_drag = None;
            state.last_drag_scroll = None;
        }
        state.selected_lines() != before
    }
}

// MyGO ui/editor/diffside.go at e577a4d7 selects in the starting pane
// and uses the scrollport edge when the pointer is outside the pane.
fn drag_scroll(ui: &mut Ui<'_>, state: &mut DiffState, list: Option<NodeId>) -> (Option<f64>, f32) {
    let (Some(pointer), Some(bounds)) = (ui.pointer_position(), list.and_then(|id| ui.rect_of(id)))
    else {
        return (None, 0.);
    };
    let upper = bounds.y0.max(0.);
    let lower = bounds.y1.min(f64::from(ui.viewport_size()[1]));
    if upper >= lower {
        return (None, 0.);
    }
    let clamped = pointer.y.clamp(upper, (lower - 0.01).max(upper));
    if !state.dragging_lines() {
        return (Some(clamped), 0.);
    }
    let distance = pointer.y - pointer.y.clamp(upper, lower);
    let now = ui.now();
    let elapsed = state
        .last_drag_scroll
        .replace(now)
        .map_or(0., |then| now.saturating_sub(then).as_secs_f32().min(0.05));
    if distance != 0. {
        ui.request_rebuild_at(now + Duration::from_millis(16));
    }
    (
        Some(clamped),
        distance.clamp(-300., 300.) as f32 * 15. * elapsed,
    )
}
