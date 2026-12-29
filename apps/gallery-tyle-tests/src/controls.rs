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
    testing::{Command, Target, TestClipboard},
};
use plico_tree::{Size, TreeTester, prelude::*};
use std::cell::RefCell;

#[derive(Debug)]
enum Fixture {
    Alert(Alert),
    Attachment(AttachmentView),
    Checkout(Checkout),
    Filename(FilenameState),
    MobileBack(Box<Screen>),
    MobileNavigation(Navigation),
    Calendar(calendar::Fixture),
    Toolbar(toolbar::Fixture),
    Sidebar(sidebar::Fixture),
    Gallery(Gallery),
    Preview(gallery::component_preview::ComponentPreview, bool),
    Cursor(CursorDemo),
    ScopedShortcuts(Scopes),
    ToggleGroup(Format),
    Segments(Segments),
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

    fn on_unhandled_key(&mut self, key: &plico::KeyEvent, now: Duration) -> bool {
        match self {
            Self::MobileBack(view) => view.on_unhandled_key(key, now),
            Self::Gallery(gallery) => gallery.0.on_unhandled_key(key, now),
            _ => false,
        }
    }

    fn on_back_gesture(
        &mut self,
        event: plico::BackGesture,
        now: Duration,
        preferences: plico::DisplayPreferences,
    ) -> bool {
        match self {
            Self::MobileBack(view) => view.on_back_gesture(event, now, preferences),
            _ => false,
        }
    }

    #[component]
    #[rustfmt::skip]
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
                button("Other").on_click(|| state.other_clicks += 1).show(ui);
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
                decimal_input("Amount", value, "0.01").min("0").max("9007199254740992.03").show(ui);
                button("Reset Amount").on_click(|| "55.50".clone_into(value)).show(ui);
                button("Outside").show(ui);
            }
            Self::Slider {
                value,
                step,
                vertical,
                disabled,
                length,
            } => {
                let (w, h) = if *vertical { (24., *length) } else { (*length, 24.) };
                slider("Volume", value, 0.0..=100.0).step(*step).vertical(*vertical).disabled(*disabled).size(w, h)
                    .show(ui);
            }
            Self::Switch { checked, disabled } => {
                switch("Notifications", checked).disabled(*disabled).show(ui);
            }
        });
    }
}

thread_local! {
    static PEER_CLIPBOARD:RefCell<TestClipboard>=RefCell::default();
    static CLIPBOARD:RefCell<TestClipboard>=RefCell::default();
    static PEER: RefCell<Option<Harness>> = const { RefCell::new(None) };
    static UI: RefCell<Option<Harness>> = const { RefCell::new(None) };
}

type Harness = TreeTester<Fixture>;

fn with_ui<R>(read: impl FnOnce(&Harness) -> R) -> R {
    UI.with_borrow(|slot| read(slot.as_ref().expect("mount a view before inspecting it")))
}

fn with_ui_mut<R>(apply: impl FnOnce(&mut Harness) -> R) -> R {
    UI.with_borrow_mut(|slot| {
        apply(
            slot.as_mut()
                .expect("mount a view before interacting with it"),
        )
    })
}

pub fn reset() {
    #[cfg(feature = "gpu-tests")]
    capture::clear();
    MENU.set(None);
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
    mount_default(Fixture::Slider {
        value: initial,
        step,
        vertical,
        disabled,
        length: length as f32,
    });
}

#[tyle::export]
pub fn mount_switch(initial: bool, disabled: bool) {
    mount_default(Fixture::Switch {
        checked: initial,
        disabled,
    });
}

fn mount_default(view: Fixture) {
    reset();
    UI.set(Some(TreeTester::new(view)));
}

fn mount(view: Fixture, size: Size) {
    reset();
    UI.set(Some(TreeTester::with_viewport(view, size)));
}

fn update(edit: impl FnOnce(&mut Fixture)) {
    with_ui_mut(|ui| ui.update(edit))
}

#[tyle::export]
pub fn resize(width: u32, height: u32) {
    with_ui_mut(|ui| ui.resize(width, height));
}

#[tyle::export]
pub fn mount_text(value: String, multiline: bool) {
    mount_default(Fixture::TextInput { value, multiline });
}

#[tyle::export]
pub fn mount_number(value: f64) {
    mount_default(Fixture::NumberField { value });
}

#[tyle::export]
pub fn mount_decimal(value: String) {
    mount_default(Fixture::DecimalField { value });
}

#[tyle::export]
pub fn number_value() -> f64 {
    with_ui(|ui| match ui.view() {
        Fixture::NumberField { value } => *value,
        _ => panic!("mount a number field first"),
    })
}

#[tyle::export]
pub fn decimal_value() -> String {
    with_ui(|ui| match ui.view() {
        Fixture::DecimalField { value } => value.clone(),
        _ => panic!("mount a decimal field first"),
    })
}

#[tyle::export]
pub fn button_disabled(label: String) -> bool {
    with_ui(|ui| ui.node(SemanticRole::Button, &label).disabled)
}
