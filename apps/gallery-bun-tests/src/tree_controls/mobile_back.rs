use std::time::Duration;

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{BackGesture, Direction, DisplayPreferences, KeyEvent, RouterTransition};
use plico_renderer::UiEvent;
use plico_tree::{
    Size, TreeTester,
    prelude::*,
    widgets::mobile::{SheetOptions, sheet},
};

use super::{Controls, TreeSession};

#[derive(Default)]
pub(super) struct Screen {
    router: Router<bool>,
    open: bool,
    rtl: bool,
}

impl TreeView for Screen {
    fn on_unhandled_key(&mut self, event: &KeyEvent, _: Duration) -> bool {
        self.router.handle_key_event(event)
    }

    fn on_back_gesture(
        &mut self,
        event: BackGesture,
        now: Duration,
        preferences: DisplayPreferences,
    ) -> bool {
        self.router.back_gesture(event, now, preferences)
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.router.history.set_title("Page");
        let direction = if self.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        ui.provide(direction, |ui| {
            let action = self.router.show(ui, |ui, detail| {
                column()
                    .size_full()
                    .align(Align::Start)
                    .show(ui, |ui| {
                        button(if detail {
                            "Open options"
                        } else {
                            "View details"
                        })
                        .show(ui)
                        .clicked()
                    })
                    .inner
                    .then_some(detail)
            });
            match action {
                Some(true) => {
                    self.open = true;
                    ui.request_rebuild();
                }
                Some(false) => {
                    self.router.history.go(true);
                    ui.request_rebuild();
                }
                None => {}
            }
        });
        sheet(
            ui,
            &mut self.open,
            "Options",
            SheetOptions::default(),
            |ui| {
                text("Preferences").show(ui);
            },
        );
    }
}

#[napi]
pub fn mount_mobile_back(rtl: Option<bool>, fade: Option<bool>) -> TreeSession {
    let mut screen = Screen {
        rtl: rtl.unwrap_or(false),
        ..Screen::default()
    };
    if fade == Some(true) {
        screen.router.history.transition = RouterTransition::Fade;
    }
    TreeSession::mount(TreeTester::with_viewport(
        Controls::MobileBack(screen),
        Size::new(390., 640.),
    ))
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn back_gesture(&mut self, phase: String, progress: Option<f64>) -> Result<bool> {
        let event = match phase.as_str() {
            "started" => BackGesture::Started,
            "progress" => BackGesture::Progress(progress.unwrap_or_default() as f32),
            "cancelled" => BackGesture::Cancelled,
            _ => return Err(Error::from_reason("unknown back gesture phase")),
        };
        let response = self
            .tester
            .source
            .dispatch(&mut self.tester.text, UiEvent::BackGesture(event));
        self.tester.frame();
        Ok(response.handled)
    }
}
