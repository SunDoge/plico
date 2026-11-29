//! MyGO ui/inspector.go: capture the pick press and its matching release.
use super::*;
impl Adapter {
    pub(super) fn picker_event(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
        left: &mut bool,
    ) -> Option<(EventResponse, bool)> {
        let handled = |redraw| {
            Some((
                EventResponse {
                    handled: true,
                    request_redraw: redraw,
                    consume_key_text: true,
                    ..EventResponse::IGNORED
                },
                redraw,
            ))
        };
        if let UiEvent::Pointer(p) = event
            && let Some((id, button)) = self.picked_pointer
            && p.properties.id == id
        {
            if p.phase == PointerPhase::Cancel
                || (p.phase == PointerPhase::Up && p.button == button)
            {
                self.picked_pointer = None;
                return handled(false);
            }
            if p.phase == PointerPhase::Down && p.button == button {
                self.picked_pointer = None;
            }
        }
        let root = engine.picking_root()?;
        if let UiEvent::Key(key) = event
            && key.phase == KeyPhase::Down
            && key.key == "Escape"
            && key.modifiers.is_empty()
        {
            engine.finish_pick(None);
            return handled(true);
        }
        let UiEvent::Pointer(p) = event else {
            return None;
        };
        let target = if matches!(p.phase, PointerPhase::Cancel | PointerPhase::Leave) {
            None
        } else {
            self.inspect_hit(engine, root, p.position)
        };
        if target.is_none() {
            // Keep normal routing outside the inspected surface, including to the dock.
            *left = engine.hover_pick(None);
            return None;
        }
        match p.phase {
            PointerPhase::Move | PointerPhase::Enter => handled(engine.hover_pick(target)),
            PointerPhase::Down => {
                engine.finish_pick(target);
                self.picked_pointer = Some((p.properties.id, p.button));
                handled(true)
            }
            PointerPhase::Up => handled(false),
            _ => None,
        }
    }
}
