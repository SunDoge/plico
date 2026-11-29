//! Bridge desktop data-transfer offers, negotiation and deferred reads.
use super::*;
use plico_renderer::{
    DropAcceptance, DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer,
    NativeDragOutcome, NativeDrop,
};
use std::ops::ControlFlow as Flow;
use winit::data_transfer::{
    DataTransferId, DataTransferSend, DataTransferSendBuilder, SendData, TypeHint, TypedData,
};
use winit::event_loop::{AsyncRequestSerial, DndAction, DragIcon};

pub(super) struct IncomingDrag {
    offer: NativeDragOffer,
    pending: Option<PendingDrop>,
}

struct PendingDrop {
    reads: Vec<DropRead>,
}

struct DropRead {
    format: DropFormat,
    serial: Option<AsyncRequestSerial>,
    data: Option<DropData>,
}

impl PendingDrop {
    fn take_drop(&mut self, action: Option<DropAction>) -> Option<NativeDrop> {
        if self.reads.iter().any(|read| read.serial.is_some()) {
            return None;
        }
        Some(NativeDrop {
            action,
            data: self
                .reads
                .iter_mut()
                .filter_map(|read| read.data.take())
                .collect(),
        })
    }
}

fn format_hint(format: DropFormat) -> TypeHint {
    match format {
        DropFormat::Text => TypeHint::Plaintext,
        DropFormat::UriList => TypeHint::UriList,
    }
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

fn outgoing_transfer(data: Arc<[DropData]>) -> Box<dyn DataTransferSend> {
    let has_text = data.iter().any(|value| matches!(value, DropData::Text(_)));
    let has_uris = data.iter().any(|value| matches!(value, DropData::Uris(_)));
    let mut transfer = DataTransferSendBuilder::new(data);
    if has_text {
        transfer.add_type(TypeHint::Plaintext, |data, _| {
            data.iter().find_map(|value| match value {
                DropData::Text(text) => Some(text.to_string()),
                DropData::Uris(_) => None,
            })
        });
    }
    if has_uris {
        transfer.add_type(TypeHint::UriList, |data, _| {
            let uris = data.iter().find_map(|value| match value {
                DropData::Uris(uris) => Some(uris),
                DropData::Text(_) => None,
            })?;
            let urls = uris
                .iter()
                .filter_map(|uri| url::Url::parse(uri).ok())
                .map(String::from)
                .collect::<Vec<_>>();
            (!urls.is_empty()).then_some(SendData::Uris(urls))
        });
    }
    transfer.build()
}

impl App {
    pub(super) fn begin_outgoing_drag(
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
        match event_loop.start_drag(window, outgoing_transfer(request.data), &actions, icon) {
            Ok(id) => {
                self.outgoing_drag = Some((id, request.id));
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

    pub(super) fn finish_outgoing_drag(&mut self, id: DataTransferId, outcome: NativeDragOutcome) {
        if self.outgoing_drag.is_some_and(|(active, _)| active == id) {
            let (_, request) = self.outgoing_drag.take().expect("matching native drag");
            self.report_outgoing_drag(request, outcome);
        }
    }

    fn report_outgoing_drag(&mut self, id: u64, outcome: NativeDragOutcome) {
        self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Finished {
            id,
            outcome,
        }));
    }

    fn outgoing_drag_icon(&mut self, _request: &NativeDragRequest) -> Option<DragIcon> {
        #[cfg(feature = "wgpu")]
        {
            let preview = _request.preview?;
            let shell = self.state.as_mut()?;
            let scale = shell.scale_factor();
            let offset = shell.content_offset();
            let image = shell.renderer.read_retained_rgba()?;
            drag_icon(&image, preview, scale, offset)
        }
        #[cfg(not(feature = "wgpu"))]
        None
    }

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
                let format = match ty.hint() {
                    Some(TypeHint::Plaintext) => Some(DropFormat::Text),
                    Some(TypeHint::UriList) => Some(DropFormat::UriList),
                    _ => None,
                };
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
        self.incoming_drag_hover(event_loop, id, &offer, FileDropPhase::Entered);
        self.incoming_drags.insert(
            id,
            IncomingDrag {
                offer,
                pending: None,
            },
        );
    }

    pub(super) fn incoming_drag_moved(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        position: PhysicalPosition<f64>,
        action: Option<DndAction>,
    ) {
        let position = self.logical_drag_position(position);
        let Some(drag) = self
            .incoming_drags
            .get_mut(&id)
            .filter(|drag| drag.pending.is_none())
        else {
            return;
        };
        drag.offer.position = Some(position);
        drag.offer.proposed_action = action.and_then(core_action);
        let offer = drag.offer.clone();
        self.incoming_drag_hover(event_loop, id, &offer, FileDropPhase::Moved);
    }

    fn incoming_drag_hover(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        offer: &NativeDragOffer,
        phase: FileDropPhase,
    ) {
        let response =
            self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Hover(offer.clone())));
        let acceptance = Self::with_file_fallback(response.native_drop, offer);
        let actions = self.supported_native_actions(&acceptance.actions);
        let _ = event_loop.set_valid_dnd_actions(id, &actions);
        if offer.formats.contains(&DropFormat::UriList) {
            self.legacy_file_phase(phase, offer.position, Vec::new());
        }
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

    fn with_file_fallback(
        acceptance: Option<DropAcceptance>,
        offer: &NativeDragOffer,
    ) -> DropAcceptance {
        acceptance.unwrap_or_else(|| {
            if offer.formats.contains(&DropFormat::UriList) {
                DropAcceptance {
                    formats: vec![DropFormat::UriList],
                    actions: vec![DropAction::Copy],
                }
            } else {
                DropAcceptance::default()
            }
        })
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
        if let Some(drag) = self.incoming_drags.remove(&id)
            && drag.offer.formats.contains(&DropFormat::UriList)
        {
            self.legacy_file_phase(FileDropPhase::Left, drag.offer.position, Vec::new());
        }
    }

    pub(super) fn incoming_drag_dropped(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: DataTransferId,
        action: Option<DndAction>,
    ) {
        let Some(drag) = self
            .incoming_drags
            .get_mut(&id)
            .filter(|drag| drag.pending.is_none())
        else {
            return;
        };
        drag.offer.proposed_action = action.and_then(core_action);
        let offer = drag.offer.clone();
        let response = self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::RequestDrop(
            offer.clone(),
        )));
        let acceptance = Self::with_file_fallback(response.native_drop, &offer);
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
        read.serial = None;
        read.data = match read.format {
            DropFormat::Text => value
                .try_as_string()
                .ok()
                .map(|text| DropData::Text(text.into())),
            DropFormat::UriList => value
                .try_as_uris()
                .ok()
                .map(|uris| DropData::Uris(uris.into())),
        };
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
        let drag = self
            .incoming_drags
            .remove(&id)
            .expect("completed native transfer");
        let paths = drop.data.iter().find_map(|data| match data {
            DropData::Uris(uris) => {
                Some(uris.iter().filter_map(|uri| file_uri_path(uri)).collect())
            }
            DropData::Text(_) => None,
        });
        self.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Drop {
            id: id.into_raw(),
            drop: (!drop.data.is_empty()).then_some(drop),
        }));
        if let Some(paths) = paths {
            self.legacy_file_phase(FileDropPhase::Dropped, drag.offer.position, paths);
        } else if drag.offer.formats.contains(&DropFormat::UriList) {
            self.legacy_file_phase(FileDropPhase::Left, drag.offer.position, Vec::new());
        }
    }

    fn legacy_file_phase(
        &mut self,
        phase: FileDropPhase,
        position: Option<[f64; 2]>,
        paths: Vec<std::path::PathBuf>,
    ) {
        self.dispatch_event(UiEvent::FileDrop(FileDropEvent {
            phase,
            position: position.map(|[x, y]| Point { x, y }),
            paths,
        }));
    }
}

#[cfg(feature = "wgpu")]
fn drag_icon(
    image: &image::RgbaImage,
    preview: plico_renderer::NativeDragPreview,
    scale: f64,
    offset: [f64; 2],
) -> Option<DragIcon> {
    use winit::icon::{Icon, RgbaIcon};

    let [x0, y0, x1, y1] = preview.bounds;
    let [px, py] = preview.grab;
    let axis = |min: i32, max: i32, grab: i32, offset: f64, limit: u32| {
        let physical = |value| ((f64::from(value) + offset) * scale).round() as i32;
        let lo = physical(min).clamp(0, limit as i32);
        let hi = physical(max).clamp(lo, limit as i32);
        if hi <= lo {
            return None;
        }
        let press = physical(grab).clamp(lo, hi - 1);
        let size = (hi - lo).min(512);
        let begin = (press - size / 2).clamp(lo, hi - size);
        Some((begin as u32, size as u32, begin - press))
    };
    let (x, width, offset_x) = axis(x0, x1, px, offset[0], image.width())?;
    let (y, height, offset_y) = axis(y0, y1, py, offset[1], image.height())?;
    let mut pixels = image::imageops::crop_imm(image, x, y, width, height).to_image();
    for pixel in pixels.pixels_mut() {
        pixel.0[3] = ((u16::from(pixel.0[3]) * 3) / 4) as u8;
    }
    let icon = Icon(Arc::new(
        RgbaIcon::new(pixels.into_raw(), width, height).ok()?,
    ));
    Some(DragIcon {
        icon,
        offset_x,
        offset_y,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outgoing_transfer_exposes_only_the_supplied_representations() {
        let data = outgoing_transfer(
            [
                DropData::Text("Open report".into()),
                DropData::Uris(
                    vec!["file:///tmp/report%20draft.txt".into(), "invalid".into()].into(),
                ),
            ]
            .into(),
        );
        assert!(
            matches!(data.data_for_type(&TypeHint::Plaintext), Some(SendData::String(text)) if text == "Open report")
        );
        assert!(
            matches!(data.data_for_type(&TypeHint::UriList), Some(SendData::Uris(uris)) if uris == ["file:///tmp/report%20draft.txt"])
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
            NativeDrop {
                data: vec![text, uris],
                action: Some(DropAction::Copy)
            }
        );
    }

    #[test]
    fn explicit_rejection_does_not_enable_legacy_window_file_acceptance() {
        let offer = NativeDragOffer {
            id: 1,
            position: None,
            formats: vec![DropFormat::UriList],
            proposed_action: None,
        };
        assert!(
            App::with_file_fallback(Some(DropAcceptance::default()), &offer)
                .formats
                .is_empty()
        );
        assert_eq!(
            App::with_file_fallback(None, &offer).formats,
            [DropFormat::UriList]
        );
    }
}
