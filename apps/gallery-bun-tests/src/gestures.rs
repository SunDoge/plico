//! Platform touch and gesture input for the headless test host.
use napi_derive::napi;
use plico_renderer::platform::event::GesturePhase;

#[napi(string_enum = "lowercase")]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[napi(string_enum = "lowercase")]
#[derive(Default)]
pub enum GestureStage {
    Started,
    #[default]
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
