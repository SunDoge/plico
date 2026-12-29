//! Bridge desktop data-transfer offers, negotiation and deferred reads.
mod formats;
pub(super) mod preview;
#[cfg(feature = "wgpu")]
use preview::drag_icon;
mod read;
mod source;
use super::*;
use formats::{drop_format, format_hint, outgoing_transfer, read_representation};
use plico_renderer::{
    DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer, NativeDragOutcome,
    NativeDrop,
};
use read::{DropRead, PendingDrop};
pub(super) use source::{OutgoingDrag, OutgoingResult};
use std::ops::ControlFlow as Flow;
use winit::data_transfer::{
    DataTransferId, DataTransferSend, DataTransferSendBuilder, SendData, TypeHint, TypedData,
};
use winit::event_loop::{AsyncRequestSerial, DndAction, DragIcon};

pub(super) struct IncomingDrag {
    offer: NativeDragOffer,
    pending: Option<PendingDrop>,
}

pub(super) fn core_action(action: DndAction) -> Option<DropAction> {
    match action {
        DndAction::Copy => Some(DropAction::Copy),
        DndAction::Move => Some(DropAction::Move),
        DndAction::Link => Some(DropAction::Link),
        _ => None,
    }
}

fn platform_action(action: DropAction) -> DndAction {
    match action {
        DropAction::Copy => DndAction::Copy,
        DropAction::Move => DndAction::Move,
        DropAction::Link => DndAction::Link,
    }
}

impl App {
    fn logical_drag_position(&self, position: PhysicalPosition<f64>) -> [f64; 2] {
        let point = self.logical_pointer_position(position);
        [point.x, point.y]
    }

    pub(super) fn incoming_drag_entered(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        position: Option<PhysicalPosition<f64>>,
    ) {
        let mut formats = Vec::new();
        if let Ok(offer) = event_loop.data_transfer(id) {
            offer.for_each_available_type(&mut |ty| {
                let format = ty.hint().and_then(drop_format);
                if let Some(format) = format
                    && !formats.contains(&format)
                {
                    formats.push(format);
                }
                Flow::Continue(())
            });
        }
        let offer = NativeDragOffer {
            id: id.into_raw(),
            position: position.map(|p| self.logical_drag_position(p)),
            formats,
            proposed_action: None,
        };
        self.incoming_drag_hover(event_loop, id, offer.clone());
        self.incoming_drags.insert(
            id,
            IncomingDrag {
                offer,
                pending: None,
            },
        );
    }

    // Drop reads in flight own the offer. Ignore further moves and drop requests.
    fn active_offer(&mut self, id: DataTransferId) -> Option<&mut NativeDragOffer> {
        let drag = self.incoming_drags.get_mut(&id)?;
        drag.pending.is_none().then_some(&mut drag.offer)
    }

    pub(super) fn incoming_drag_moved(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        position: PhysicalPosition<f64>,
        action: Option<DndAction>,
    ) {
        let position = self.logical_drag_position(position);
        let Some(drag) = self.active_offer(id) else {
            return;
        };
        drag.position = Some(position);
        drag.proposed_action = action.and_then(core_action);
        let offer = drag.clone();
        self.incoming_drag_hover(event_loop, id, offer);
    }

    fn incoming_drag_hover(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        offer: NativeDragOffer,
    ) {
        let response = self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Hover(offer)));
        let acceptance = response.native_drop.unwrap_or_default();
        let actions = self.supported_native_actions(&acceptance.actions);
        let _ = event_loop.set_valid_dnd_actions(id, &actions);
    }

    fn drag_window_handle(&self) -> Option<RawWindowHandle> {
        let window = self.state.as_ref()?.window();
        window.window_handle().ok().map(|handle| handle.as_raw())
    }

    fn supported_native_actions(&self, actions: &[DropAction]) -> Vec<DndAction> {
        let handle = self.drag_window_handle();
        actions
            .iter()
            .copied()
            .filter(|action| match handle {
                Some(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)) => {
                    *action == DropAction::Copy
                }
                Some(RawWindowHandle::Wayland(_)) => *action != DropAction::Link,
                _ => true,
            })
            .map(platform_action)
            .collect()
    }

    pub(super) fn incoming_drag_left(&mut self, id: DataTransferId) {
        self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Leave(id.into_raw())));
        if self
            .incoming_drags
            .get(&id)
            .is_some_and(|drag| drag.pending.is_some())
        {
            // A platform can close its drag feedback before the asynchronous reads finish.
            return;
        }
        self.incoming_drags.remove(&id);
    }

    pub(super) fn incoming_drag_dropped(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        action: Option<DndAction>,
    ) {
        let Some(drag) = self.active_offer(id) else {
            return;
        };
        drag.proposed_action = action.and_then(core_action);
        let offer = drag.clone();
        let response =
            self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::RequestDrop(offer)));
        let acceptance = response.native_drop.unwrap_or_default();
        let actions = self.supported_native_actions(&acceptance.actions);
        let mut reads = Vec::new();
        if !actions.is_empty() && action.is_none_or(|action| actions.contains(&action)) {
            for format in acceptance.formats {
                let serial = event_loop
                    .fetch_data_transfer(id, &format_hint(format))
                    .ok();
                reads.push(DropRead {
                    format,
                    serial,
                    data: None,
                });
            }
        }
        if let Some(drag) = self.incoming_drags.get_mut(&id) {
            drag.pending = Some(PendingDrop { reads });
        }
        self.finish_incoming_drag(id);
    }

    pub(super) fn incoming_drag_data(
        &mut self,
        id: DataTransferId,
        serial: AsyncRequestSerial,
        value: &dyn TypedData,
    ) {
        let Some(read) = self
            .incoming_drags
            .get_mut(&id)
            .and_then(|drag| drag.pending.as_mut())
            .and_then(|pending| {
                pending
                    .reads
                    .iter_mut()
                    .find(|read| read.serial == Some(serial))
            })
        else {
            return;
        };
        read.receive(read_representation(read.format, value));
        self.finish_incoming_drag(id);
    }

    fn finish_incoming_drag(&mut self, id: DataTransferId) {
        let Some(drop) = self
            .incoming_drags
            .get_mut(&id)
            .and_then(|drag| drag.pending.as_mut()?.take_drop(drag.offer.proposed_action))
        else {
            return;
        };
        self.incoming_drags.remove(&id);
        self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Drop {
            id: id.into_raw(),
            drop: (!drop.data.is_empty()).then_some(drop),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outgoing_transfer_exposes_only_the_supplied_representations() {
        let data = outgoing_transfer(
            NativeDrop {
                action: None,
                data: vec![
                    DropData::Text("Open report".into()),
                    DropData::Uris(
                        vec!["file:///tmp/report%20draft.txt".into(), "invalid".into()].into(),
                    ),
                ],
            }
            .transfer_data()
            .unwrap(),
        );
        std::assert_matches!(
            data.data_for_type(&TypeHint::Plaintext),
            Some(SendData::String(text)) if text == "Open report"
        );
        std::assert_matches!(
            data.data_for_type(&TypeHint::UriList),
            Some(SendData::Uris(uris)) if uris == ["file:///tmp/report%20draft.txt"]
        );
        assert!(data.data_for_type(&TypeHint::Html).is_none());
    }

    #[cfg(feature = "wgpu")]
    #[test]
    fn native_preview_crops_the_committed_pixels_and_keeps_the_press_hotspot() {
        use plico_renderer::NativeDragPreview;
        use winit::icon::RgbaIcon;

        let image = image::RgbaImage::from_pixel(100, 80, image::Rgba([20, 40, 60, 255]));
        let icon = drag_icon(
            &image,
            NativeDragPreview {
                bounds: [2, 3, 12, 13],
                grab: [7, 6],
            },
            2.,
            [4., 5.],
        )
        .unwrap();
        assert_eq!([icon.offset_x, icon.offset_y], [-10, -6]);
        let image = icon.icon.cast_ref::<RgbaIcon>().unwrap();
        assert_eq!([image.width(), image.height()], [20, 20]);
        assert_eq!(&image.buffer()[..4], &[20, 40, 60, 191]);
    }

    #[test]
    fn async_formats_are_delivered_in_preference_order_after_the_last_read() {
        let mut pending = PendingDrop {
            reads: vec![
                DropRead {
                    format: DropFormat::Text,
                    serial: Some(AsyncRequestSerial::get()),
                    data: None,
                },
                DropRead {
                    format: DropFormat::UriList,
                    serial: Some(AsyncRequestSerial::get()),
                    data: None,
                },
            ],
        };
        assert!(pending.take_drop(None).is_none());
        let uris = DropData::Uris(vec!["file:///tmp/report.txt".into()].into());
        pending.reads[1].serial = None;
        pending.reads[1].data = Some(uris.clone());
        assert!(pending.take_drop(None).is_none());
        let text = DropData::Text("Report".into());
        pending.reads[0].serial = None;
        pending.reads[0].data = Some(text.clone());
        assert_eq!(
            pending.take_drop(Some(DropAction::Copy)).unwrap(),
            NativeDrop::copy([text, uris])
        );
    }
}
