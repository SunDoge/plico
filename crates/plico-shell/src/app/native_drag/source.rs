//! Start and finish outgoing desktop transfers.
use super::*;

pub(in crate::app) struct OutgoingDrag {
    id: DataTransferId,
    request_id: u64,
    actions: Vec<DndAction>,
}

pub(in crate::app) enum OutgoingResult {
    Dropped(Option<DndAction>),
    Canceled,
}

fn dropped_outcome(action: Option<DndAction>, offered: &[DndAction]) -> NativeDragOutcome {
    match action {
        Some(action) => match core_action(action) {
            Some(effect) if offered.contains(&action) => NativeDragOutcome::Dropped(Some(effect)),
            Some(effect) => NativeDragOutcome::Failed(format!(
                "Destination returned disallowed drag operation {effect:?}"
            )),
            None => NativeDragOutcome::Failed(format!(
                "Destination returned unsupported drag operation {action:?}"
            )),
        },
        None => NativeDragOutcome::Dropped(None),
    }
}

impl App {
    pub(in crate::app) fn begin_outgoing_drag(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window: WindowId,
        request: NativeDragRequest,
    ) {
        if self.outgoing_drag.is_some() {
            self.report_outgoing_drag(
                request.id,
                NativeDragOutcome::Failed("A native drag is already active".into()),
            );
            return;
        }
        if matches!(
            self.drag_window_handle(),
            Some(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_))
        ) {
            self.report_outgoing_drag(
                request.id,
                NativeDragOutcome::Failed(
                    "Starting a system drag requires Wayland on Linux".into(),
                ),
            );
            return;
        }
        // winit-wayland 0.31 beta 4 starts a drag with the last pointer-button
        // serial. A touch-down serial is required for a touch implicit grab.
        if request.touch && matches!(self.drag_window_handle(), Some(RawWindowHandle::Wayland(_))) {
            self.report_outgoing_drag(
                request.id,
                NativeDragOutcome::Failed(
                    "The Wayland backend cannot start a system drag from touch input".into(),
                ),
            );
            return;
        }
        let actions = self.supported_native_actions(&request.actions);
        if actions.is_empty() {
            self.report_outgoing_drag(
                request.id,
                NativeDragOutcome::Failed(
                    "No requested operation is supported by this backend".into(),
                ),
            );
            return;
        }
        let icon = self.outgoing_drag_icon(&request);
        let transfer = outgoing_transfer(request.data);
        if transfer.available_types().is_empty() {
            self.report_outgoing_drag(
                request.id,
                NativeDragOutcome::Failed("No supported native drag formats".into()),
            );
            return;
        }
        match event_loop.start_drag(window, transfer, &actions, icon) {
            Ok(id) => {
                self.outgoing_drag = Some(OutgoingDrag {
                    id,
                    request_id: request.id,
                    actions,
                });
                // The OS owns the release from here. Its drop event can arrive
                // without a matching pointer release to this window.
                let primary = button_mask(PointerButton::Primary);
                self.pointer_buttons &= !primary;
                for (_, buttons, _) in self.pointer_states.values_mut() {
                    *buttons &= !primary;
                }
            }
            Err(error) => {
                self.report_outgoing_drag(request.id, NativeDragOutcome::Failed(error.to_string()))
            }
        }
    }

    pub(in crate::app) fn finish_outgoing_drag(
        &mut self,
        id: DataTransferId,
        result: OutgoingResult,
    ) {
        if self
            .outgoing_drag
            .as_ref()
            .is_some_and(|drag| drag.id == id)
        {
            let drag = self.outgoing_drag.take().expect("matching native drag");
            let outcome = match result {
                OutgoingResult::Dropped(action) => dropped_outcome(action, &drag.actions),
                OutgoingResult::Canceled => NativeDragOutcome::Canceled,
            };
            self.report_outgoing_drag(drag.request_id, outcome);
        }
    }

    fn report_outgoing_drag(&mut self, id: u64, outcome: NativeDragOutcome) {
        self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Finished {
            id,
            outcome,
        }));
    }

    fn outgoing_drag_icon(&mut self, request: &NativeDragRequest) -> Option<DragIcon> {
        let shell = self.state.as_mut()?;
        // Winit passes bitmap sizes and offsets to AppKit in points and to
        // Wayland on an unscaled wl_surface. Win32 consumes physical pixels.
        let icon_scale = if cfg!(target_os = "windows") {
            shell.scale_factor()
        } else {
            1.
        };
        if let Some(image) = &request.image
            && let Some(icon) = preview::image_icon(image.image.data(), image.hotspot, icon_scale)
        {
            return Some(icon);
        }
        #[cfg(feature = "wgpu")]
        {
            let preview = request.preview?;
            let scale = shell.scale_factor();
            let offset = shell.content_offset();
            let image = shell.renderer.read_retained_rgba()?;
            drag_icon(&image, preview, scale, offset)
        }
        #[cfg(not(feature = "wgpu"))]
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_unsupported_effect_is_distinct_from_an_unreported_effect() {
        assert!(matches!(
            dropped_outcome(Some(DndAction::Private), &[DndAction::Copy]),
            NativeDragOutcome::Failed(_)
        ));
        assert!(matches!(
            dropped_outcome(Some(DndAction::Link), &[DndAction::Copy]),
            NativeDragOutcome::Failed(_)
        ));
        assert_eq!(
            dropped_outcome(None, &[DndAction::Copy]),
            NativeDragOutcome::Dropped(None)
        );
        assert_eq!(
            dropped_outcome(Some(DndAction::Link), &[DndAction::Link]),
            NativeDragOutcome::Dropped(Some(DropAction::Link))
        );
    }
}
