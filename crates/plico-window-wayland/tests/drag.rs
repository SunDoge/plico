//! Run both peers on an isolated compositor with scripts/wayland-drag-smoke.sh.
#![cfg(target_os = "linux")]
use plico_renderer::{
    DropAcceptance, DropAction, DropData, DropFormat, EventResponse, FrameSource,
    NativeDragEvent as Drag, NativeDragOutcome, NativeDragRequest, NativeDrop, PointerPhase,
    UiEvent, WindowOptions,
};

struct Peer {
    source: bool,
    action: DropAction,
    reject: bool,
    file: Option<std::path::PathBuf>,
    started: bool,
    done: bool,
}
fn payload() -> NativeDrop {
    NativeDrop {
        data: vec![
            DropData::Text("你好 Plico".repeat(16384).into()),
            DropData::Html("<b>Plico</b>".into()),
        ],
        action: Some(DropAction::Copy),
    }
}
impl plico_window::Host for Peer {
    fn source(&mut self) -> &mut dyn FrameSource {
        self
    }
    fn drag_pixels(
        &mut self,
        _: &mut plico_wgpu::WgpuWindow,
        _: &NativeDragRequest,
    ) -> Option<plico_window::DragPixels> {
        Some(plico_window::DragPixels {
            size: [16, 16],
            offset: [-8, -8],
            bytes: [50, 60, 90, 180].repeat(16 * 16),
        })
    }
    fn poll(&mut self, commands: &mut Vec<plico_renderer::WindowCommand>) -> bool {
        if self.done && self.started {
            self.started = false;
            let title = match (self.reject, self.source) {
                (true, true) => "TransferCanceled",
                (true, false) => "DropRejected",
                _ => "TransferComplete",
            };
            commands.push(plico_renderer::WindowCommand::SetTitle(title.into()));
        }
        false
    }
}
impl FrameSource for Peer {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::from_rgb8(27, 32, 52)
    }
    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        let mut r = EventResponse::default();
        match event {
            UiEvent::Pointer(p)
                if self.source
                    && !self.started
                    && p.phase == PointerPhase::Move
                    && p.buttons & 1 != 0 =>
            {
                self.started = true;
                r.start_native_drag = Some(NativeDragRequest {
                    id: 1,
                    touch: p.properties.pointer_type == plico_renderer::PointerType::Touch,
                    actions: [self.action].into(),
                    data: payload().transfer_data().unwrap(),
                    image: None,
                    preview: None,
                });
            }
            UiEvent::NativeDrag(Drag::Hover(_) | Drag::RequestDrop(_)) if !self.source => {
                r.native_drop = Some(DropAcceptance {
                    formats: if self.file.is_some() {
                        vec![DropFormat::UriList]
                    } else {
                        vec![DropFormat::Text, DropFormat::Html]
                    },
                    actions: vec![self.action],
                });
            }
            UiEvent::NativeDrag(Drag::Drop { drop, .. }) => {
                assert!(!self.source);
                let received = drop.expect("accepted transfer");
                assert_eq!(received.action, Some(self.action));
                if let Some(expected) = &self.file {
                    let files = received.transfer_data().unwrap().files().unwrap();
                    assert_eq!(files.as_slice(), std::slice::from_ref(expected));
                    self.started = true;
                } else {
                    assert!(
                        received.data == payload().data,
                        "corrupt or reordered representations"
                    );
                }
                self.done = true;
                self.started |= self.reject;
                r.handled = !self.reject;
            }
            UiEvent::NativeDrag(Drag::Finished { id, outcome }) => {
                assert!(self.source);
                assert_eq!(id, 1);
                if self.reject {
                    assert_eq!(outcome, NativeDragOutcome::Canceled);
                } else {
                    assert_eq!(outcome, NativeDragOutcome::Dropped(Some(self.action)));
                }
                self.done = true;
            }
            _ => {}
        }
        r
    }
}
fn run(source: bool, file: Option<std::path::PathBuf>) {
    let title = if source { "DragSender" } else { "DragReceiver" };
    let mut peer = Peer {
        source,
        file,
        action: if std::env::var_os("PLICO_TEST_MOVE_DROP").is_some() {
            DropAction::Move
        } else {
            DropAction::Copy
        },
        reject: std::env::var_os("PLICO_TEST_REJECT_DROP").is_some(),
        started: false,
        done: false,
    };
    plico_window_wayland::run_host(
        WindowOptions::new()
            .title(title)
            .decorations(false)
            .initial_inner_size(320, 240),
        &mut peer,
    )
    .unwrap();
    // A compositor can defer cancelling a rejected drop. It must never
    // acknowledge it as a successful move.
    assert!(
        peer.done || (source && peer.reject),
        "{title} did not finish"
    );
}
#[test]
#[ignore = "needs two clients on an isolated compositor"]
fn sender() {
    run(true, None)
}
#[test]
#[ignore = "needs two clients on an isolated compositor"]
fn receiver() {
    run(false, None)
}

#[test]
#[ignore = "requires scripts/wayland-dolphin-smoke.sh"]
fn file_receiver() {
    let path = std::env::var_os("PLICO_TEST_DROP_FILE").expect("expected fixture path");
    run(false, Some(path.into()))
}
