//! Headless control matrices mounted directly in the retained tree.

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::SemanticRole;
use plico_runtime::testing::{Command, dispatch};
use plico_tree::{TreeTester, prelude::*};

use crate::{
    accessibility::ControlState,
    input::KeyModifier,
    session::{Target, test_error},
};

#[napi(object)]
pub struct SliderConfig {
    pub initial: f64,
    pub step: f64,
    pub vertical: bool,
    pub disabled: bool,
    pub length: f64,
}

#[napi(object)]
pub struct SwitchConfig {
    pub initial: bool,
    pub disabled: bool,
}

enum Controls {
    Slider { config: SliderConfig, value: f64 },
    Switch { checked: bool, disabled: bool },
    TextInput { value: String },
}

impl TreeView for Controls {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).show(ui, |ui| match self {
            Self::Slider { config, value } => {
                let length = config.length as f32;
                let (width, height) = if config.vertical {
                    (24., length)
                } else {
                    (length, 24.)
                };
                slider("Volume", value, 0.0..=100.0)
                    .step(config.step)
                    .vertical(config.vertical)
                    .disabled(config.disabled)
                    .size(width, height)
                    .show(ui);
            }
            Self::Switch { checked, disabled } => {
                switch("Notifications", checked)
                    .disabled(*disabled)
                    .show(ui);
            }
            Self::TextInput { value } => {
                text_input("Message", value).show(ui);
            }
        });
    }
}

#[napi]
pub struct TreeSession {
    tester: TreeTester<Controls>,
}

impl TreeSession {
    fn apply(&mut self, command: Command) -> Result<()> {
        dispatch(&mut self.tester.source, &mut self.tester.text, &command).map_err(test_error)?;
        self.tester.frame();
        Ok(())
    }
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn control(&self, target: Target) -> Result<ControlState> {
        let role = SemanticRole::from_name(&target.role).ok_or_else(|| {
            Error::from_reason(format!("unknown semantic role {:?}", target.role))
        })?;
        let snapshot = self.tester.semantics();
        let node = snapshot
            .node_by_role(role, &target.label, target.occurrence())
            .ok_or_else(|| {
                Error::from_reason(format!(
                    "missing or ambiguous {} {:?}",
                    target.role, target.label
                ))
            })?;
        Ok(ControlState::from_node(&snapshot, node))
    }

    #[napi]
    pub fn click_at(&mut self, x: f64, y: f64) -> Result<()> {
        self.apply(Command::PointerMove { x, y })?;
        self.apply(Command::PointerDown { x, y })?;
        self.apply(Command::PointerUp { x, y })
    }

    #[napi]
    pub fn key(&mut self, key: String, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        let mut flags = plico::Modifiers::empty();
        for modifier in modifiers.unwrap_or_default() {
            flags |= plico::Modifiers::from(modifier);
        }
        for phase in [plico::KeyPhase::Down, plico::KeyPhase::Up] {
            self.apply(Command::KeyEvent {
                event: plico::KeyEvent::logical(phase, &key, flags),
            })?;
        }
        Ok(())
    }

    #[napi]
    pub fn type_text(&mut self, text: String) -> Result<()> {
        self.apply(Command::Text { text })
    }

    #[napi]
    pub fn click(&mut self, target: Target) -> Result<()> {
        let occurrence = target.occurrence();
        self.apply(Command::PointerClick {
            role: target.role,
            label: target.label,
            occurrence,
        })
    }

    #[napi]
    pub fn set_numeric_value(&mut self, label: String, value: f64) -> Result<()> {
        self.apply(Command::SetValue { label, value })
    }

    #[napi]
    pub fn drag(&mut self, x: f64, y: f64, to_x: f64, to_y: f64) -> Result<()> {
        if ![x, y, to_x, to_y].into_iter().all(f64::is_finite) {
            return Err(test_error(plico_runtime::testing::Error::PointerPosition));
        }
        self.apply(Command::PointerMove { x, y })?;
        self.apply(Command::PointerDown { x, y })?;
        self.apply(Command::PointerMove { x: to_x, y: to_y })?;
        self.apply(Command::PointerUp { x: to_x, y: to_y })
    }
}

#[napi]
pub fn mount_slider(config: SliderConfig) -> Result<TreeSession> {
    if !(0.0..=100.0).contains(&config.initial)
        || !config.step.is_finite()
        || config.step <= 0.
        || !(config.length as f32).is_finite()
        || config.length < 1.
    {
        return Err(Error::from_reason(
            "slider requires an initial value in [0, 100], a positive finite step, and a finite length of at least one pixel",
        ));
    }
    Ok(TreeSession {
        tester: TreeTester::new(Controls::Slider {
            value: config.initial,
            config,
        }),
    })
}

#[napi]
pub fn mount_switch(config: SwitchConfig) -> TreeSession {
    TreeSession {
        tester: TreeTester::new(Controls::Switch {
            checked: config.initial,
            disabled: config.disabled,
        }),
    }
}

#[napi]
pub fn mount_text_input(initial: String) -> TreeSession {
    TreeSession {
        tester: TreeTester::new(Controls::TextInput { value: initial }),
    }
}
