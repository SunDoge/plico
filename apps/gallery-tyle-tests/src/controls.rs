use plico_renderer::{
    SemanticRole, SemanticToggleState,
    testing::{Command, TestClipboard},
};
use plico_tree::{TreeTester, prelude::*};
use std::cell::RefCell;

#[derive(Debug)]
enum Fixture {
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
        Theme::light()
    }

    #[component]
    fn show(&mut self, ui: &mut Ui) {
        column().align(Align::Start).show(ui, |ui| match self {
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
    static UI: RefCell<Option<TreeTester<Fixture>>> = const { RefCell::new(None) };
}

pub fn reset() {
    UI.set(None);
}

pub fn current_fixture() -> String {
    UI.with_borrow(|ui| format!("{:?}", ui.as_ref().map(TreeTester::view)))
}

#[tyle::export]
pub fn mount_slider(initial: f64, step: f64, vertical: bool, disabled: bool, length: f64) {
    assert!((0.0..=100.).contains(&initial) && step.is_finite() && step > 0.);
    assert!((length as f32).is_finite() && length >= 1.);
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
    UI.set(Some(TreeTester::new(Fixture::Switch {
        checked: initial,
        disabled,
    })));
}

#[derive(tyle::Tyle)]
pub struct Control {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    numeric: Option<f64>,
    checked: Option<bool>,
    disabled: bool,
    focused: bool,
}

#[tyle::export]
pub fn inspect() -> Control {
    UI.with_borrow(|ui| {
        let t = ui.as_ref().expect("mount before inspect");
        let node = match t.view() {
            Fixture::Slider { .. } => t.node(SemanticRole::Slider, "Volume"),
            Fixture::Switch { .. } => t.node(SemanticRole::Switch, "Notifications"),
        };
        let [left, top, right, bottom] = node.bounds.map(f64::from);
        Control {
            left,
            top,
            right,
            bottom,
            numeric: node.numeric_value,
            disabled: node.disabled,
            checked: node.states.checked.map(|s| match s {
                SemanticToggleState::On => true,
                SemanticToggleState::Off => false,
                SemanticToggleState::Mixed => panic!("unexpected mixed toggle"),
            }),
            focused: t.semantics().focus == Some(node.id),
        }
    })
}

fn dispatch(command: Command) -> Result<(), plico_renderer::testing::Error> {
    UI.with_borrow_mut(|ui| {
        let t = ui.as_mut().expect("mount before input");
        TestClipboard::default().dispatch(
            &mut t.source,
            &mut t.text,
            &command,
            plico::Modifiers::empty(),
        )?;
        t.frame();
        Ok(())
    })
}

#[tyle::export]
pub fn click_at(x: f64, y: f64) {
    dispatch(Command::PointerMove { x, y }).unwrap();
    dispatch(Command::PointerDown { x, y }).unwrap();
    dispatch(Command::PointerUp { x, y }).unwrap();
}

#[tyle::export]
pub fn drag(x: f64, y: f64, to_x: f64, to_y: f64) {
    dispatch(Command::PointerMove { x, y }).unwrap();
    dispatch(Command::PointerDown { x, y }).unwrap();
    dispatch(Command::PointerMove { x: to_x, y: to_y }).unwrap();
    dispatch(Command::PointerUp { x: to_x, y: to_y }).unwrap();
}

#[tyle::export]
pub fn key(name: String) {
    for phase in [plico::KeyPhase::Down, plico::KeyPhase::Up] {
        dispatch(Command::KeyEvent {
            event: plico::KeyEvent::logical(phase, &name, plico::Modifiers::empty()),
        })
        .unwrap();
    }
}

#[tyle::export]
pub fn set_value(label: String, value: f64) -> bool {
    dispatch(Command::SetValue { label, value }).is_ok()
}
