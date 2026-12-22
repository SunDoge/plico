//! Two separate clients on the private display from wayland-clipboard-smoke.sh.
#![cfg(all(
    target_os = "linux",
    feature = "wgpu",
    any(feature = "wayland", feature = "clipboard")
))]
use plico_renderer::{
    ClipboardRequest, EventResponse, FrameSource, KeyPhase, UiEvent, WindowCommand, WindowOptions,
};
use plico_shell::{
    ClipboardContent, EffectCompletion, EffectPayload, EffectQueue, EffectRequest, EffectResult,
};

const CUSTOM: &str = "application/x-plico-test";
fn content() -> ClipboardContent {
    ClipboardContent {
        text: Some("你好 Plico".repeat(16384)),
        html: Some("<b>Plico</b>".into()),
        files: vec!["/tmp/文件 #1".into()],
        formats: [(CUSTOM.into(), vec![1, 2, 3])].into(),
        ..Default::default()
    }
}
#[derive(Default)]
struct Peer {
    queue: EffectQueue,
    invalidated_read: bool,
}
impl Peer {
    fn title(&mut self, title: &str) {
        self.queue.push(EffectPayload::WindowControl {
            window_id: None,
            command: WindowCommand::SetTitle(title.into()),
        });
    }
}
impl FrameSource for Peer {
    fn base_color(&self) -> peniko::Color {
        peniko::Color::BLACK
    }
    fn handle_event(&mut self, event: UiEvent) -> EventResponse {
        let mut r = EventResponse::default();
        match event {
            UiEvent::Key(k) if k.phase == KeyPhase::Down => match k.code.as_str() {
                "KeyC" => {
                    r.clipboard = Some(ClipboardRequest::WriteContent(Box::new(content())));
                    self.title("Copied");
                }
                "KeyV" => r.clipboard = Some(ClipboardRequest::Read),
                "KeyR" => {
                    self.queue.push(EffectPayload::ClipboardReadFormats {
                        formats: vec![CUSTOM.into()],
                    });
                }
                "KeyH" => {
                    self.queue.push(EffectPayload::ClipboardReadContent);
                }
                "KeyJ" => {
                    self.queue.push(EffectPayload::ClipboardReadFormats {
                        formats: vec!["image/webp".into()],
                    });
                }
                "KeyX" => {
                    self.queue.push(EffectPayload::ClipboardClearIfOwned);
                    self.title("Cleared");
                }
                "KeyL" => {
                    self.queue.push(EffectPayload::ClipboardListFormats);
                }
                "KeyW" => {
                    self.queue.push(EffectPayload::ClipboardRead);
                    self.title("Reading");
                }
                _ => {}
            },
            UiEvent::Paste(text) => {
                if text == "replacement" {
                    self.title(if self.invalidated_read {
                        "ReplacementAfterRead"
                    } else {
                        "Replacement"
                    });
                } else {
                    assert!(Some(text) == content().text);
                    self.title("Pasted");
                }
            }
            _ => {}
        }
        r
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.queue.pop()
    }
    fn complete_effect(&mut self, c: EffectCompletion) {
        match c.result {
            EffectResult::Unit => {}
            EffectResult::ClipboardText(None) => {
                self.invalidated_read = true;
                self.title("ReadInvalidated");
            }
            EffectResult::ClipboardFormats(types) => {
                if types.is_empty() {
                    self.title("Empty");
                } else if types.iter().any(|mime| mime == "image/jpeg") {
                    assert!(types.iter().any(|mime| mime == "image/png"));
                    self.title("ImageListed");
                } else {
                    assert!(types.iter().any(|t| t == CUSTOM));
                    self.title("Listed");
                }
            }
            EffectResult::ClipboardContent(data) => {
                if data.html.as_deref() == Some("<b>café</b>") {
                    assert!(data.text.is_none());
                    self.title("QualifiedHtml");
                } else if let Some(image) = data.image {
                    assert_eq!((image.width, image.height), (3, 2));
                    assert!(image.rgba.as_chunks::<4>().0.iter().all(|pixel| {
                        pixel[0] > 240 && pixel[1] < 20 && pixel[2] < 20 && pixel[3] == 255
                    }));
                    if let Some(webp) = data.formats.get("image/webp") {
                        assert_eq!(&webp[..4], b"RIFF");
                        assert_eq!(&webp[8..12], b"WEBP");
                        self.title("WebpReceived");
                    } else {
                        assert!(data.formats.is_empty());
                        self.title("ImageReceived");
                    }
                } else {
                    assert!(data == content(), "clipboard content mismatch");
                    self.title("Received");
                }
            }
            _ => panic!("unexpected clipboard effect"),
        }
    }
}
fn run(titles: &[&str]) {
    assert!(
        std::env::var("WAYLAND_DISPLAY")
            .unwrap()
            .starts_with("plico-smoke-")
    );
    let services = plico_shell::DesktopServices::new().clipboard();
    let outcome = services.run_windows(
        titles
            .iter()
            .map(|title| {
                (
                    Box::new(Peer::default()) as Box<dyn FrameSource>,
                    WindowOptions::new().title(*title).decorations(false),
                )
            })
            .collect(),
        Default::default(),
    );
    outcome.unwrap();
}
#[test]
#[ignore = "requires an isolated compositor"]
fn sender() {
    run(&["ClipAnchor", "ClipSender"])
}
#[test]
#[ignore = "requires an isolated compositor"]
fn receiver() {
    run(&["ClipReceiver"])
}
