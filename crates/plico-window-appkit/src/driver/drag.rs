//! AppKit pasteboard transport. Reference: MyGO internal/darwin/surface_drag.go.
//! AppKit asks for a synchronous operation inside sendEvent. The view queues
//! offers, then uses the last answer from the host for this sequence only.
use super::{input::View, *};
use objc2::{AnyThread, DefinedClass, runtime::ProtocolObject};
use objc2_foundation::{NSArray, NSData, NSRect, NSString};
use plico_renderer::{
    DropAction, DropFormat, NativeDragEvent as Drag, NativeDragOffer, NativeDragOutcome,
    NativeDragRequest, NativeDrop,
};
use std::cell::Cell;

pub(super) type Info = ProtocolObject<dyn NSDraggingInfo>;
type Op = NSDragOperation;

#[derive(Default)]
pub(super) struct State {
    pub outgoing: Cell<Option<(u64, Op)>>,
    pub accepted: Cell<Option<i64>>,
}

fn types() -> [(&'static NSString, DropFormat); 5] {
    // SAFETY: AppKit owns these immutable pasteboard type constants.
    unsafe {
        [
            (NSPasteboardTypeFileURL, DropFormat::UriList),
            (NSPasteboardTypeURL, DropFormat::UriList),
            (NSPasteboardTypeString, DropFormat::Text),
            (NSPasteboardTypeHTML, DropFormat::Html),
            (NSPasteboardTypePNG, DropFormat::Png),
        ]
    }
}

fn operation(action: DropAction) -> Op {
    match action {
        DropAction::Copy => Op::Copy,
        DropAction::Move => Op::Move,
        DropAction::Link => Op::Link,
    }
}

impl View {
    pub fn register_drag(&self) {
        self.registerForDraggedTypes(&NSArray::from_slice(&types().map(|(ty, _)| ty)));
    }
    fn offer(&self, info: &Info) -> NativeDragOffer {
        let point = self.convertPoint_fromView(info.draggingLocation(), None);
        let mut formats = Vec::new();
        if let Some(available) = info.draggingPasteboard().types() {
            for (ty, f) in types() {
                if available.containsObject(ty) && !formats.contains(&f) {
                    formats.push(f);
                }
            }
        }
        NativeDragOffer {
            id: info.draggingSequenceNumber() as i64,
            position: Some([point.x, point.y]),
            formats,
            proposed_action: Some(DropAction::Copy),
        }
    }
    pub fn hover_drag(&self, info: &Info) -> Op {
        if !info.draggingSourceOperationMask().contains(Op::Copy) {
            return Op::None;
        }
        let offer = self.offer(info);
        let accepted = self.ivars().drag.accepted.get() == Some(offer.id);
        self.send(UiEvent::NativeDrag(Drag::Hover(offer)));
        if accepted { Op::Copy } else { Op::None }
    }
    pub fn receive_drag(&self, info: &Info) -> bool {
        let offer = self.offer(info);
        let id = offer.id;
        if self.ivars().drag.accepted.take() != Some(id)
            || !info.draggingSourceOperationMask().contains(Op::Copy)
        {
            return false;
        }
        let pb = info.draggingPasteboard();
        let mut data = Vec::new();
        for (ty, format) in types() {
            if format == DropFormat::UriList {
                let Some(items) = pb.pasteboardItems() else {
                    continue;
                };
                let urls: Vec<_> = items
                    .iter()
                    .filter_map(|item| item.stringForType(ty).map(|s| s.to_string()))
                    .collect();
                if !urls.is_empty()
                    && !data
                        .iter()
                        .any(|v| matches!(v, plico_renderer::DropData::Uris(_)))
                {
                    data.push(plico_renderer::DropData::Uris(urls.into()));
                }
            } else if let Some(bytes) = pb.dataForType(ty)
                && let Some(value) =
                    plico_window::drag::decode(format, format.mime(), bytes.to_vec())
            {
                data.push(value);
            }
        }
        if data.is_empty() {
            return false;
        }
        self.send(UiEvent::NativeDrag(Drag::RequestDrop(offer)));
        self.send(UiEvent::NativeDrag(Drag::Drop {
            id,
            drop: Some(NativeDrop {
                data,
                action: Some(DropAction::Copy),
            }),
        }));
        true
    }
    pub fn end_drag(&self, op: Op) {
        if let Some((id, allowed)) = self.ivars().drag.outgoing.take() {
            let outcome = [DropAction::Copy, DropAction::Move, DropAction::Link]
                .into_iter()
                .find(|&a| (op & allowed).contains(operation(a)))
                .map_or(NativeDragOutcome::Canceled, |a| {
                    NativeDragOutcome::Dropped(Some(a))
                });
            self.send(UiEvent::NativeDrag(Drag::Finished { id, outcome }));
        }
    }
    pub fn start_drag(
        &self,
        req: &NativeDragRequest,
        pixels: Option<plico_window::DragPixels>,
    ) -> Option<()> {
        if self.ivars().drag.outgoing.get().is_some() {
            return None;
        }
        let event = self.ivars().drag_start.take()?;
        let mask = req
            .actions
            .iter()
            .copied()
            .map(operation)
            .fold(Op::None, |a, b| a | b);
        if mask.is_empty() {
            return None;
        }
        let mut writers = Vec::new();
        for url in req.data.urls().unwrap_or_default() {
            let writer = NSPasteboardItem::new();
            let ty = types()[usize::from(!url.starts_with("file:"))].0;
            if writer.setString_forType(&NSString::from_str(&url), ty) {
                writers.push(writer)
            }
        }
        for (ty, format) in types().into_iter().skip(2) {
            if let Ok(bytes) = req.data.read(format.mime()) {
                let writer = writers
                    .first()
                    .cloned()
                    .unwrap_or_else(NSPasteboardItem::new);
                if writer.setData_forType(&NSData::with_bytes(&bytes), ty) && writers.is_empty() {
                    writers.push(writer)
                }
            }
        }
        if writers.is_empty() {
            return None;
        }
        let pos = self.convertPoint_fromView(event.locationInWindow(), None);
        let scale = if req.image.is_some() {
            1.
        } else {
            self.window()?.backingScaleFactor()
        };
        let (image, frame) = pixels
            .and_then(|pixels| preview(pixels, pos, scale))
            .or_else(|| {
                Some((
                    NSImage::imageNamed(&NSString::from_str("NSApplicationIcon"))?,
                    NSRect::new(pos, NSSize::new(32., 32.)),
                ))
            })?;
        let items: Vec<_> = writers
            .iter()
            .map(|w| {
                let item = NSDraggingItem::initWithPasteboardWriter(
                    NSDraggingItem::alloc(),
                    ProtocolObject::from_ref(&**w),
                );
                // SAFETY: contents is an NSImage retained by the dragging item.
                unsafe { item.setDraggingFrame_contents(frame, Some(&image)) };
                item
            })
            .collect();
        self.ivars().drag.outgoing.set(Some((req.id, mask)));
        self.beginDraggingSessionWithItems_event_source(
            &NSArray::from_retained_slice(&items),
            &event,
            ProtocolObject::from_ref(self),
        );
        Some(())
    }
}

fn preview(
    pixels: plico_window::DragPixels,
    mut origin: NSPoint,
    scale: f64,
) -> Option<(Retained<NSImage>, NSRect)> {
    let [w, h] = pixels.size;
    let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if len == 0 || pixels.bytes.len() != len {
        return None;
    }
    // SAFETY: AppKit allocates a non-planar RGBA buffer with the requested
    // stride. The source is a separate, length-checked straight-alpha slice.
    let bitmap = unsafe {
        let rep=NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),std::ptr::null_mut(),w as isize,h as isize,8,4,true,false,
            NSDeviceRGBColorSpace,NSBitmapFormat::AlphaNonpremultiplied,w as isize*4,32)?;
        let dst = std::ptr::NonNull::new(rep.bitmapData())?;
        dst.as_ptr()
            .copy_from_nonoverlapping(pixels.bytes.as_ptr(), len);
        rep
    };
    let size = NSSize::new(w as f64 / scale, h as f64 / scale);
    origin.x += pixels.offset[0] as f64 / scale;
    origin.y += pixels.offset[1] as f64 / scale;
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&bitmap);
    Some((image, NSRect::new(origin, size)))
}
