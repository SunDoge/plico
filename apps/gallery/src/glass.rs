//! One moving application backdrop, one glass surface, and crisp foreground controls.
use std::time::Duration;
mod retained;
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, plico::Defaults)]
#[serde(default)]
pub struct Glass {
    #[initial(18.)]
    pub blur: f64,
    #[initial(0.32)]
    pub tint: f64,
    #[initial(true)]
    pub moving: bool,
    #[initial(true)]
    pub enabled: bool,
    pub saved: bool,
    elapsed: f64,
    last: Option<Duration>,
}
