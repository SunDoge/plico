use crate::session::{Session, test_error};
use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::{prelude::*, widgets::mobile};
use plico_runtime::{HostView, KeyEvent};

#[derive(Default)]
struct Screen {
    router: plico::Router<bool>,
    open: bool,
    rtl: bool,
}

impl HostView for Screen {
    fn on_unhandled_key(&mut self, event: &KeyEvent) -> bool {
        self.router.handle_key_event(event)
    }

    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let direction = if self.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        column(cx)
            .grow(1.)
            .width_percent(100.)
            .direction(direction)
            .children(|cx| {
                self.router
                    .view()
                    .page_label("Page")
                    .show(cx, |cx, detail| {
                        if detail {
                            if button(cx).text("Open options").clicked() {
                                self.open = true;
                            }
                        } else if button(cx).text("View details").clicked() {
                            self.router.go(true);
                        }
                    });
            });
        mobile::sheet(cx, &mut self.open, "Options", Default::default(), |cx| {
            text(cx, "Preferences");
        });
    }
}

#[napi]
pub fn mount_mobile_back(rtl: Option<bool>, fade: Option<bool>) -> Result<Session> {
    let mut screen = Screen {
        rtl: rtl.unwrap_or(false),
        ..Screen::default()
    };
    if fade == Some(true) {
        screen.router.transition = plico::RouterTransition::Fade;
    }
    Session::mount_component(screen, 390, 640)
}

#[napi]
impl Session {
    #[napi]
    pub fn back_gesture(&mut self, phase: String, progress: Option<f64>) -> Result<bool> {
        use plico::BackGesture::*;
        let event = match phase.as_str() {
            "started" => Started,
            "progress" => Progress(progress.unwrap_or_default() as f32),
            "cancelled" => Cancelled,
            _ => return Err(napi::Error::from_reason("unknown back gesture phase")),
        };
        Ok(self
            .tester
            .dispatch_event(plico_renderer::UiEvent::BackGesture(event))
            .map_err(test_error)?
            .handled)
    }

    #[napi]
    pub fn set_reduced_motion(&mut self, reduced: bool) -> Result<()> {
        self.tester
            .dispatch_event(plico_renderer::UiEvent::WindowMetrics(
                plico_renderer::WindowMetrics {
                    reduced_motion: reduced,
                    ..Default::default()
                },
            ))
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn system_back(&mut self) -> Result<bool> {
        self.tester.system_back().map_err(test_error)
    }
}
