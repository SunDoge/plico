#[cfg(feature = "gpu-tests")]
mod capture;
#[cfg(feature = "gpu-tests")]
pub use capture::*;
mod alert;
mod attachment;
mod calendar;
mod clipboard;
mod editor;
mod events;
mod gestures;
mod menu;
mod mobile_back;
mod mobile_navigation;
mod pointer;
mod preview;
mod selection;
mod semantics;
mod shell;
mod shortcuts;
mod sidebar;
mod toolbar;

pub use alert::*;
pub use attachment::*;
pub use calendar::*;
pub use clipboard::*;
pub use editor::*;
pub use events::*;
pub use gestures::*;
pub use menu::*;
pub use mobile_back::*;
pub use mobile_navigation::*;
pub use pointer::*;
pub use preview::*;
pub use selection::*;
pub use semantics::*;
pub use shell::*;
pub use shortcuts::*;
pub use sidebar::*;
pub use toolbar::*;

use plico_renderer::{
    FrameSource, SemanticRole, SemanticToggleState,
    testing::{Command, TestClipboard},
};
use plico_tree::{Size, TreeTester, prelude::*};
use std::cell::RefCell;

#[derive(Debug)]
enum Fixture {
    Alert(alert::Alert),
    Attachment(attachment::AttachmentView),
    Checkout(Checkout),
    Filename(FilenameState),
    MobileBack(Box<mobile_back::Screen>),
    MobileNavigation(mobile_navigation::Navigation),
    Calendar(calendar::Fixture),
    Toolbar(toolbar::Fixture),
    Sidebar(sidebar::Fixture),
    Gallery(shell::Gallery),
    Preview(gallery::component_preview::ComponentPreview, bool),
    Cursor(pointer::CursorDemo),
    ScopedShortcuts(shortcuts::Scopes),
    ToggleGroup(selection::Format),
    Segments(selection::Segments),
    TextInput {
        value: String,
        multiline: bool,
    },
    NumberField {
        value: f64,
    },
    DecimalField {
        value: String,
    },
    Slider {
        value: f64,
        step: f64,
        vertical: bool,
        disabled: bool,
        length: f32,
    },
    Switch {
        checked: bool,
        disabled: bool,
    },
}

impl TreeView for Fixture {
    fn theme(&self) -> Theme {
        match self {
            Self::Gallery(gallery) => gallery.0.theme(),
            Self::Preview(preview, large) => {
                let mut theme = preview.theme(Theme::light());
                if *large {
                    theme.metrics.font_size = theme.metrics.font_size.saturating_add(2);
                }
                theme
            }
            _ => Theme::light(),
        }
    }

    fn take_effect(&mut self) -> Option<plico_renderer::EffectRequest> {
        match self {
            Self::Gallery(gallery) => gallery.0.take_effect(),
            _ => None,
        }
    }

    fn on_unhandled_key(&mut self, key: &plico::KeyEvent, now: std::time::Duration) -> bool {
        match self {
            Self::MobileBack(view) => view.on_unhandled_key(key, now),
            Self::Gallery(gallery) => gallery.0.on_unhandled_key(key, now),
            _ => false,
        }
    }

    fn on_back_gesture(
        &mut self,
        event: plico::BackGesture,
        now: std::time::Duration,
        preferences: plico::DisplayPreferences,
    ) -> bool {
        match self {
            Self::MobileBack(view) => view.on_back_gesture(event, now, preferences),
            _ => false,
        }
    }

    #[component]
    fn show(&mut self, ui: &mut Ui) {
        if let Self::Gallery(gallery) = self {
            return gallery.0.show(ui);
        }
        if let Self::Alert(view) = self {
            return view.show(ui);
        }
        if let Self::Attachment(view) = self {
            return view.show(ui);
        }
        if let Self::Preview(preview, _) = self {
            return preview.show(ui);
        }
        column().align(Align::Start).show(ui, |ui| match self {
            Self::Alert(_) | Self::Attachment(_) | Self::Preview(..) | Self::Gallery(_) => {
                unreachable!()
            }
            Self::Checkout(fixture) => fixture.show(ui),
            Self::Filename(state) => {
                if editable_text(&mut state.name).show(ui).changed {
                    state.changes += 1;
                }
                if button("Other").show(ui).clicked() {
                    state.other_clicks += 1;
                }
            }
            Self::Sidebar(view) => view.show(ui),
            Self::MobileBack(view) => view.show(ui),
            Self::MobileNavigation(view) => view.show(ui),
            Self::Calendar(view) => view.show(ui),
            Self::Toolbar(view) => view.show(ui),
            Self::Cursor(cursor) => cursor.show(ui),
            Self::ScopedShortcuts(scopes) => scopes.show(ui),
            Self::ToggleGroup(fixture) => fixture.show(ui),
            Self::Segments(fixture) => fixture.show(ui),
            Self::TextInput { value, multiline } => {
                if *multiline {
                    text_area("Notes", value).size(240., 96.).show(ui);
                } else {
                    text_input("Message", value).show(ui);
                }
            }
            Self::NumberField { value } => {
                number_input("Count", value, 0. ..=10., 0.5).show(ui);
                button("Outside").show(ui);
            }
            Self::DecimalField { value } => {
                decimal_input("Amount", value, "0.01")
                    .min("0")
                    .max("9007199254740992.03")
                    .show(ui);
                if button("Reset Amount").show(ui).clicked() {
                    "55.50".clone_into(value);
                }
                button("Outside").show(ui);
            }
            Self::Slider {
                value,
                step,
                vertical,
                disabled,
                length,
            } => {
                let (w, h) = if *vertical {
                    (24., *length)
                } else {
                    (*length, 24.)
                };
                slider("Volume", value, 0.0..=100.0)
                    .step(*step)
                    .vertical(*vertical)
                    .disabled(*disabled)
                    .size(w, h)
                    .show(ui);
            }
            Self::Switch { checked, disabled } => {
                switch("Notifications", checked)
                    .disabled(*disabled)
                    .show(ui);
            }
        });
    }
}

thread_local! {
    static PEER_CLIPBOARD:RefCell<TestClipboard>=RefCell::default();
    static CLIPBOARD:RefCell<TestClipboard>=RefCell::default();
    static PEER: RefCell<Option<TreeTester<Fixture>>> = const { RefCell::new(None) };
    static UI: RefCell<Option<TreeTester<Fixture>>> = const { RefCell::new(None) };
}

pub fn reset() {
    #[cfg(feature = "gpu-tests")]
    capture::clear();
    menu::MENU.set(None);
    PEER_CLIPBOARD.set(TestClipboard::default());
    CLIPBOARD.set(TestClipboard::default());
    UI.set(None);
    PEER.set(None);
}

pub fn current_fixture() -> String {
    UI.with_borrow(|ui| format!("{:?}", ui.as_ref().map(TreeTester::view)))
}

#[tyle::export]
pub fn mount_slider(initial: f64, step: f64, vertical: bool, disabled: bool, length: f64) {
    assert!((0.0..=100.).contains(&initial) && step.is_finite() && step > 0.);
    assert!((length as f32).is_finite() && length >= 1.);
    reset();
    UI.set(Some(TreeTester::new(Fixture::Slider {
        value: initial,
        step,
        vertical,
        disabled,
        length: length as f32,
    })));
}

#[tyle::export]
pub fn mount_switch(initial: bool, disabled: bool) {
    reset();
    UI.set(Some(TreeTester::new(Fixture::Switch {
        checked: initial,
        disabled,
    })));
}

fn mount(view: Fixture, size: Size) {
    reset();
    UI.set(Some(TreeTester::with_viewport(view, size)));
}

fn update(edit: impl FnOnce(&mut Fixture)) {
    UI.with_borrow_mut(|ui| {
        let t = ui.as_mut().unwrap();
        edit(t.view_mut());
        t.source.request_rebuild();
        t.frame();
    });
}

#[tyle::export]
pub fn resize(width: u32, height: u32) {
    assert!(width > 0 && height > 0, "viewport size must be positive");
    UI.with_borrow_mut(|ui| ui.as_mut().unwrap().resize(width, height));
}

#[tyle::export]
pub fn mount_text(value: String, multiline: bool) {
    reset();
    UI.set(Some(TreeTester::new(Fixture::TextInput {
        value,
        multiline,
    })));
}

#[tyle::export]
pub fn mount_number(value: f64) {
    reset();
    UI.set(Some(TreeTester::new(Fixture::NumberField { value })));
}

#[tyle::export]
pub fn mount_decimal(value: String) {
    reset();
    UI.set(Some(TreeTester::new(Fixture::DecimalField { value })));
}

#[tyle::export]
pub fn number_value() -> f64 {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        Fixture::NumberField { value } => *value,
        _ => panic!("mount a number field first"),
    })
}

#[tyle::export]
pub fn decimal_value() -> String {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        Fixture::DecimalField { value } => value.clone(),
        _ => panic!("mount a decimal field first"),
    })
}

#[tyle::export]
pub fn button_disabled(label: String) -> bool {
    UI.with_borrow(|ui| {
        ui.as_ref()
            .unwrap()
            .node(SemanticRole::Button, &label)
            .disabled
    })
}
