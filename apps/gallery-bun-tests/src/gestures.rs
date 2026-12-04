//! Exercise the same touch and native gesture events that a window dispatches.
use crate::session::{Session, test_error};
use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico_renderer::platform::event::{GestureEvent, GesturePhase, Point, PointerPhase, UiEvent};

#[napi(string_enum = "lowercase")]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[napi(string_enum = "lowercase")]
pub enum GestureStage {
    Started,
    Changed,
    Ended,
    Cancelled,
}

impl From<GestureStage> for GesturePhase {
    fn from(stage: GestureStage) -> Self {
        match stage {
            GestureStage::Started => Self::Started,
            GestureStage::Changed => Self::Changed,
            GestureStage::Ended => Self::Ended,
            GestureStage::Cancelled => Self::Cancelled,
        }
    }
}

impl Session {
    fn dispatch_gesture(&mut self, event: GestureEvent) -> Result<()> {
        self.tester
            .dispatch_event(UiEvent::Gesture(event))
            .map(drop)
            .map_err(test_error)
    }
}

#[napi]
impl Session {
    /// Send a primary touch contact through the host gesture router.
    #[napi]
    pub fn touch_at(
        &mut self,
        phase: TouchPhase,
        x: f64,
        y: f64,
        contact: Option<u32>,
        primary: Option<bool>,
    ) -> Result<()> {
        let phase = match phase {
            TouchPhase::Down => PointerPhase::Down,
            TouchPhase::Move => PointerPhase::Move,
            TouchPhase::Up => PointerPhase::Up,
            TouchPhase::Cancel => PointerPhase::Cancel,
        };
        self.tester
            .touch_at(
                phase,
                Point { x, y },
                contact.unwrap_or(1),
                primary.unwrap_or(true),
            )
            .map_err(test_error)
    }

    /// Relative magnification around the most recent pointer position.
    #[napi]
    pub fn pinch(&mut self, delta: f64, stage: Option<GestureStage>) -> Result<()> {
        self.dispatch_gesture(GestureEvent::Pinch {
            position: None,
            delta,
            phase: stage.unwrap_or(GestureStage::Changed).into(),
        })
    }

    /// Native trackpad translation in logical pixels.
    #[napi]
    pub fn pan(&mut self, dx: f64, dy: f64, stage: Option<GestureStage>) -> Result<()> {
        self.dispatch_gesture(GestureEvent::Pan {
            delta_x: dx,
            delta_y: dy,
            phase: stage.unwrap_or(GestureStage::Changed).into(),
        })
    }

    /// Native counter-clockwise rotation in degrees.
    #[napi]
    pub fn rotate(&mut self, degrees: f64, stage: Option<GestureStage>) -> Result<()> {
        self.dispatch_gesture(GestureEvent::Rotation {
            delta: degrees,
            phase: stage.unwrap_or(GestureStage::Changed).into(),
        })
    }

    #[napi]
    pub fn smart_zoom(&mut self) -> Result<()> {
        self.dispatch_gesture(GestureEvent::DoubleTap)
    }
}
