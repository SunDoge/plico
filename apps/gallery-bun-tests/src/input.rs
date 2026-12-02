use std::time::Duration;

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{KeyEvent, KeyPhase, Modifiers};
use plico_renderer::platform::event::{GesturePhase, Point, UiEvent, WheelDeltaMode, WheelEvent};
use plico_runtime::testing::Command;

use crate::session::{Session, Target, test_error};

#[napi(string_enum = "lowercase")]
pub enum KeyModifier {
    Primary,
    Shift,
    Control,
    Alt,
    Meta,
}

impl From<KeyModifier> for Modifiers {
    fn from(modifier: KeyModifier) -> Self {
        match modifier {
            KeyModifier::Primary if cfg!(target_os = "macos") => Modifiers::META,
            KeyModifier::Primary | KeyModifier::Control => Modifiers::CONTROL,
            KeyModifier::Shift => Modifiers::SHIFT,
            KeyModifier::Alt => Modifiers::ALT,
            KeyModifier::Meta => Modifiers::META,
        }
    }
}

impl Session {
    fn key_phase(
        &mut self,
        phase: KeyPhase,
        key: &str,
        modifiers: Modifiers,
        repeat: bool,
        code: Option<String>,
    ) -> Result<()> {
        let mut event = KeyEvent::logical(phase, key, modifiers);
        event.code = code.unwrap_or_default();
        event.repeat = repeat;
        self.tester
            .dispatch_event(UiEvent::Key(event))
            .map(drop)
            .map_err(test_error)
    }

    fn pointer_command(&mut self, command: Command, modifiers: Modifiers) -> Result<()> {
        self.tester
            .apply_command_with_pointer_modifiers(&command, modifiers)
            .map_err(test_error)
    }

    pub(crate) fn execute(&mut self, command: Command) -> Result<()> {
        self.tester.apply_command(&command).map_err(test_error)
    }
}

#[napi]
impl Session {
    #[napi]
    pub fn click(&mut self, target: Target, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        let occurrence = target.occurrence();
        self.pointer_command(
            Command::PointerClick {
                role: target.role,
                label: target.label,
                occurrence,
            },
            modifier_flags(modifiers.unwrap_or_default()),
        )
    }

    #[napi]
    pub fn semantic_click(&mut self, target: Target) -> Result<()> {
        let occurrence = target.occurrence();
        self.execute(Command::Click {
            role: target.role,
            label: target.label,
            occurrence,
        })
    }

    #[napi]
    pub fn set_expanded(&mut self, label: String, expanded: bool) -> Result<()> {
        self.execute(Command::SetExpanded { label, expanded })
    }

    #[napi]
    pub fn set_numeric_value(&mut self, label: String, value: f64) -> Result<()> {
        self.execute(Command::SetValue { label, value })
    }

    #[napi]
    pub fn secondary_click(
        &mut self,
        target: Target,
        modifiers: Option<Vec<KeyModifier>>,
    ) -> Result<()> {
        let occurrence = target.occurrence();
        self.pointer_command(
            Command::SecondaryClick {
                role: target.role,
                label: target.label,
                occurrence,
            },
            modifier_flags(modifiers.unwrap_or_default()),
        )
    }

    #[napi]
    pub fn focus(&mut self, target: Target) -> Result<()> {
        let occurrence = target.occurrence();
        self.execute(Command::Focus {
            role: target.role,
            label: target.label,
            occurrence,
        })
    }

    #[napi]
    pub fn hover(&mut self, label: String) -> Result<()> {
        self.tester
            .move_to(&label)
            .and_then(|_| self.tester.advance_frame(Duration::ZERO))
            .map_err(test_error)
    }

    #[napi]
    pub fn click_at(&mut self, x: f64, y: f64, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        let flags = modifier_flags(modifiers.unwrap_or_default());
        self.pointer_command(Command::PointerMove { x, y }, flags)?;
        self.pointer_command(Command::PointerDown { x, y }, flags)?;
        self.pointer_command(Command::PointerUp { x, y }, flags)
    }

    #[napi]
    pub fn move_pointer(
        &mut self,
        x: f64,
        y: f64,
        modifiers: Option<Vec<KeyModifier>>,
    ) -> Result<()> {
        self.pointer_command(
            Command::PointerMove { x, y },
            modifier_flags(modifiers.unwrap_or_default()),
        )
    }

    #[napi]
    pub fn press_at(&mut self, x: f64, y: f64, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        self.pointer_command(
            Command::PointerDown { x, y },
            modifier_flags(modifiers.unwrap_or_default()),
        )
    }

    #[napi]
    pub fn release_at(
        &mut self,
        x: f64,
        y: f64,
        modifiers: Option<Vec<KeyModifier>>,
    ) -> Result<()> {
        self.pointer_command(
            Command::PointerUp { x, y },
            modifier_flags(modifiers.unwrap_or_default()),
        )
    }

    /// Deliver a native window focus transition, including held-input cleanup.
    #[napi]
    pub fn set_window_focus(&mut self, focused: bool) -> Result<()> {
        self.tester
            .dispatch_event(UiEvent::Focus(focused))
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn key_down(
        &mut self,
        key: String,
        modifiers: Option<Vec<KeyModifier>>,
        repeat: Option<bool>,
        code: Option<String>,
    ) -> Result<()> {
        self.key_phase(
            KeyPhase::Down,
            &key,
            modifier_flags(modifiers.unwrap_or_default()),
            repeat.unwrap_or(false),
            code,
        )
    }

    #[napi]
    pub fn key_up(
        &mut self,
        key: String,
        modifiers: Option<Vec<KeyModifier>>,
        code: Option<String>,
    ) -> Result<()> {
        self.key_phase(
            KeyPhase::Up,
            &key,
            modifier_flags(modifiers.unwrap_or_default()),
            false,
            code,
        )
    }

    #[napi]
    pub fn drag_by(&mut self, label: String, dx: f64, dy: f64) -> Result<()> {
        self.tester
            .drag_by(&label, dx, dy)
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn scroll(&mut self, x: f64, y: f64, dx: f64, dy: f64) -> Result<()> {
        if ![x, y, dx, dy].into_iter().all(f64::is_finite) {
            return Err(Error::from_reason(
                "scroll coordinates and deltas must be finite",
            ));
        }
        self.tester
            .dispatch_event(UiEvent::Wheel(WheelEvent {
                position: Point { x, y },
                delta_x: dx,
                delta_y: dy,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn key(&mut self, key: String, modifiers: Option<Vec<KeyModifier>>) -> Result<()> {
        if let Some(modifiers) = modifiers {
            let modifiers = modifier_flags(modifiers);
            for phase in [KeyPhase::Down, KeyPhase::Up] {
                self.key_phase(phase, &key, modifiers, false, None)?;
            }
            Ok(())
        } else {
            self.execute(Command::Key { key })?;
            self.tester
                .advance_frame(Duration::ZERO)
                .map_err(test_error)
        }
    }

    #[napi]
    pub fn type_text(&mut self, text: String) -> Result<()> {
        self.execute(Command::Text { text })
    }
}

fn modifier_flags(modifiers: Vec<KeyModifier>) -> Modifiers {
    modifiers
        .into_iter()
        .fold(Modifiers::empty(), |flags, modifier| {
            flags | Modifiers::from(modifier)
        })
}
