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
    fn execute(&mut self, command: Command) -> Result<()> {
        self.tester.execute(command).map(drop).map_err(test_error)
    }
}

#[napi]
impl Session {
    #[napi]
    pub fn click(&mut self, target: Target) -> Result<()> {
        let occurrence = target.occurrence();
        self.execute(Command::PointerClick {
            role: target.role,
            label: target.label,
            occurrence,
        })
    }

    #[napi]
    pub fn secondary_click(&mut self, target: Target) -> Result<()> {
        let occurrence = target.occurrence();
        self.execute(Command::SecondaryClick {
            role: target.role,
            label: target.label,
            occurrence,
        })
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
            .and_then(|_| self.tester.advance(Duration::ZERO))
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn click_at(&mut self, x: f64, y: f64) -> Result<()> {
        self.tester.move_pointer(x, y).map_err(test_error)?;
        self.tester.press_at(x, y).map_err(test_error)?;
        self.tester.release_at(x, y).map(drop).map_err(test_error)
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
            let modifiers = modifiers
                .into_iter()
                .fold(Modifiers::empty(), |flags, modifier| {
                    flags | Modifiers::from(modifier)
                });
            for phase in [KeyPhase::Down, KeyPhase::Up] {
                let event = KeyEvent::logical(phase, &key, modifiers);
                self.tester
                    .dispatch_event(UiEvent::Key(event))
                    .map_err(test_error)?;
            }
            Ok(())
        } else {
            self.tester
                .key(key)
                .and_then(|_| self.tester.advance(Duration::ZERO))
                .map(drop)
                .map_err(test_error)
        }
    }

    #[napi]
    pub fn type_text(&mut self, text: String) -> Result<()> {
        self.tester.type_text(text).map(drop).map_err(test_error)
    }
}
