use std::time::Duration;

use plico::{BackGesture, Direction, DisplayPreferences, KeyEvent, RouterTransition};
use plico_renderer::{FrameSource, UiEvent};
use plico_tree::{
    Size,
    prelude::*,
    widgets::mobile::{SheetOptions, sheet},
};

use super::{Fixture, UI, mount};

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

#[tyle::export]
pub fn mount_mobile_back(rtl: bool, fade: bool) {
    let mut screen = Screen {
        rtl,
        ..Screen::default()
    };
    if fade {
        screen.router.history.transition = RouterTransition::Fade;
    }
    mount(Fixture::MobileBack(Box::new(screen)), Size::new(390., 640.))
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Screen")
            .field("open", &self.open)
            .field("rtl", &self.rtl)
            .finish_non_exhaustive()
    }
}

#[tyle::export]
pub fn back_gesture(phase: String, progress: f64) -> bool {
    let event = match phase.as_str() {
        "started" => BackGesture::Started,
        "progress" => BackGesture::Progress(progress as f32),
        "cancelled" => BackGesture::Cancelled,
        _ => panic!("unknown back gesture phase: {phase}"),
    };
    UI.with_borrow_mut(|ui| {
        ui.as_mut()
            .unwrap()
            .dispatch_event(UiEvent::BackGesture(event))
            .handled
    })
}

#[tyle::export]
pub fn system_back() -> bool {
    UI.with_borrow_mut(|ui| {
        let t = ui.as_mut().unwrap();
        let _ = t.source.prepare_for_event(&mut t.text);
        let handled = t.source.system_back();
        t.frame();
        handled
    })
}
