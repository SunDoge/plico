use super::*;
use crate::{
    EffectCompletion, EffectErrorCode, EffectPayload, EffectQueue, EffectRequest, EffectResult,
};

#[derive(Default)]
struct Probe {
    queue: EffectQueue,
    replies: Arc<Mutex<Vec<EffectCompletion>>>,
}

impl FrameSource for Probe {
    fn base_color(&self) -> Color {
        Color::BLACK
    }
    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.queue.pop()
    }
    fn complete_effect(&mut self, completion: EffectCompletion) {
        self.replies.lock().unwrap().push(completion);
    }
    fn handle_event(&mut self, _: UiEvent) -> EventResponse {
        EventResponse {
            clipboard: Some(ClipboardRequest::Read),
            ..Default::default()
        }
    }
}

#[test]
fn source_screenshots_write_the_reserved_file_and_report_failures_once() {
    use plico_renderer::ScreenshotRequest;
    use std::path::{Path, PathBuf};

    #[derive(Default)]
    struct Capture(Vec<(PathBuf, Result<PathBuf, String>)>);
    impl FrameSource for Capture {
        fn base_color(&self) -> Color {
            Color::BLACK
        }
        fn complete_screenshot(&mut self, path: &Path, result: Result<PathBuf, String>) {
            self.0.push((path.to_owned(), result));
        }
    }
    let services = DesktopServices::new();
    assert!(services.screenshot.is_none());
    assert!(Capture::may_request_screenshots());
    let complete = services.with_source_screenshots().screenshot.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reported.png");
    let request = |name: &str| ScreenshotRequest {
        path: path.clone(),
        file: std::fs::File::create(dir.path().join(name)).unwrap(),
    };
    let mut source = Capture::default();
    let image = image::RgbaImage::from_pixel(2, 1, image::Rgba([10, 20, 30, 40]));
    complete(&mut source, request("reserved.png"), Ok(image.clone()));
    let error = "capture failed".to_owned();
    complete(&mut source, request("failed.png"), Err(error.clone()));
    assert_eq!(
        source.0,
        [(path.clone(), Ok(path.clone())), (path.clone(), Err(error))]
    );
    assert!(!path.exists());
    assert_eq!(
        image::open(dir.path().join("reserved.png"))
            .unwrap()
            .to_rgba8(),
        image
    );
    assert!(
        std::fs::read(dir.path().join("failed.png"))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn automatic_registration_matches_compiled_services() {
    let services = DesktopServices::full();
    assert_eq!(services.clipboard.is_some(), cfg!(feature = "clipboard"));
    assert_eq!(services.open_url.is_some(), cfg!(feature = "open-url"));
    assert_eq!(
        services.notifications.is_some(),
        cfg!(feature = "notifications")
    );
    assert_eq!(services.dialogs.is_some(), cfg!(feature = "dialogs"));
}

#[test]
fn missing_services_complete_once_and_leave_core_commands_available() {
    use EffectErrorCode::Unsupported;
    for (services, validation) in [
        (DesktopServices::new(), Unsupported),
        (DesktopServices::interactive(), Unsupported),
        #[cfg(all(feature = "notifications", feature = "open-url"))]
        (
            DesktopServices::new().notifications().open_url().open_url(),
            EffectErrorCode::InvalidRequest,
        ),
    ] {
        let mut probe = Probe::default();
        let replies = probe.replies.clone();
        let expected = [
            (EffectPayload::ClipboardRead, Unsupported),
            (EffectPayload::DialogOpen(Default::default()), Unsupported),
            (
                EffectPayload::OpenUrl {
                    url: "javascript:void(0)".into(),
                },
                validation,
            ),
            (
                EffectPayload::NotificationShow(crate::NotificationRequest {
                    title: String::new(),
                    body: None,
                    icon: None,
                    silent: true,
                }),
                validation,
            ),
        ]
        .map(|(payload, code)| {
            let op = payload.op();
            (probe.queue.push(payload), op, code)
        });
        let exit = probe.queue.push(EffectPayload::ApplicationExit);
        let mut app = App::with_services(Box::new(probe), WindowOptions::default(), services);
        assert!(app.drain_effects());
        assert!(!app.drain_effects());
        assert!(app.application_exit_requested);
        assert!(app.pending_modal_effects.is_empty());
        let replies = replies.lock().unwrap();
        assert_eq!(replies.len(), expected.len() + 1);
        for (reply, (id, op, error)) in replies.iter().zip(expected) {
            assert_eq!((reply.id, reply.op), (id, op));
            assert!(matches!(reply.result,EffectResult::Error{code,..} if code==error));
        }
        assert_eq!(replies.last().unwrap().id, exit);
        assert_eq!(replies.last().unwrap().result, EffectResult::Unit);
    }
}

#[test]
#[cfg(any(feature = "clipboard", all(target_os = "linux", feature = "wayland")))]
fn clipboard_registration_routes_input_and_deferred_effects_together() {
    let mut services = DesktopServices::new().clipboard();
    let clipboard = services.clipboard.as_mut().unwrap();
    clipboard.input = |_, req, response| {
        assert!(matches!(req, ClipboardRequest::Read));
        response.request_redraw = true;
    };
    clipboard.submit = |app, req| {
        assert!(matches!(req.payload, EffectPayload::ClipboardRead));
        app.effect_sender()
            .send(req.reply(EffectResult::ClipboardText(Some("ok".into()))))
            .unwrap();
        None
    };
    let mut probe = Probe::default();
    let replies = probe.replies.clone();
    let id = probe.queue.push(EffectPayload::ClipboardRead);
    let mut app = App::with_services(Box::new(probe), WindowOptions::default(), services);
    assert!(app.drain_effects());
    assert!(replies.lock().unwrap().is_empty());
    assert!(app.poll_effect_completions());
    assert!(app.dispatch_event(UiEvent::Focus(true)).request_redraw);
    let replies = replies.lock().unwrap();
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].id, id);
    assert_eq!(
        replies[0].result,
        EffectResult::ClipboardText(Some("ok".into()))
    );
}

#[cfg(all(
    feature = "wgpu",
    any(target_os = "linux", target_os = "windows", target_os = "macos")
))]
#[test]
fn native_text_policy_is_independent_of_other_services() {
    for services in [
        DesktopServices::new(),
        DesktopServices::interactive(),
        DesktopServices::full(),
    ] {
        for (policy, enabled) in [(services, true), (services.native_text_only(), false)] {
            let mut app =
                App::with_services(Box::new(Probe::default()), WindowOptions::default(), policy);
            let mut frame = plico_window::WindowFrame::default();
            // Input can request geometry before the first surface is ready.
            frame.maintain(&mut app).unwrap();
            assert_eq!(frame.text.has_portable_fallback(), enabled);
            assert_eq!(policy.clipboard.is_some(), services.clipboard.is_some());
        }
    }
}
