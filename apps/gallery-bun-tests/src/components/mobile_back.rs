use crate::session::{Session, test_error};
use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::{prelude::*, widgets::mobile};
use plico_runtime::{HostView, KeyEvent};

#[derive(Default)]
struct Screen {
    router: plico::Router<bool>,
    open: bool,
}

impl HostView for Screen {
    fn on_unhandled_key(&mut self, event: &KeyEvent) -> bool {
        self.router.handle_key_event(event)
    }

    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        if self.router.current() {
            if button(cx).text("Open options").clicked() {
                self.open = true;
            }
        } else if button(cx).text("View details").clicked() {
            self.router.go(true);
        }
        mobile::sheet(cx, &mut self.open, "Options", Default::default(), |cx| {
            text(cx, "Preferences");
        });
    }
}

#[napi]
pub fn mount_mobile_back() -> Result<Session> {
    Session::mount_component(Screen::default(), 390, 640)
}

#[napi]
impl Session {
    #[napi]
    pub fn system_back(&mut self) -> Result<bool> {
        self.tester.system_back().map_err(test_error)
    }
}
