//! Project drag samples into the parent's axes as MyGO does in ui/draggable.go.
use super::*;
use plico_renderer::Point;

impl Adapter {
    pub(super) fn update_drag_contact(
        &self,
        engine: &mut Engine,
        phase: PointerPhase,
        point: Point,
        previous: Option<Entity>,
        began: bool,
    ) -> bool {
        let owner = if phase == PointerPhase::Up {
            previous
        } else {
            self.pressed
        };
        let Some(owner) = owner else {
            return false;
        };
        if began
            && engine
                .node(owner)
                .is_some_and(|n| n.style.tracks_pointer_drag)
        {
            engine.begin_drag_contact(owner, [point.x, point.y], engine.time().now);
        }
        let Some([x, y]) = engine.drag_contact_origin(owner) else {
            return false;
        };
        let Some(parent) = engine.parent(owner).and_then(|id| self.backend_id(id)) else {
            return false;
        };
        let (Some(start), Some(end)) = (
            self.layout_point(parent, x, y),
            self.layout_point(parent, point.x, point.y),
        ) else {
            return false;
        };
        let crossed_slop = (point.x - x).hypot(point.y - y) >= 4.;
        engine.update_drag_contact(
            owner,
            [(end.x - start.x) as f32, (end.y - start.y) as f32],
            crossed_slop,
        )
    }
}
