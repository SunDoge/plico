//! One moving application backdrop, one glass surface, and crisp foreground controls.
use std::time::Duration;
mod retained;
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Glass {
    pub blur: f64,
    pub tint: f64,
    pub moving: bool,
    pub enabled: bool,
    pub saved: bool,
    elapsed: f64,
    last: Option<Duration>,
}
impl Default for Glass {
    fn default() -> Self {
        Self {
            blur: 18.,
            tint: 0.32,
            moving: true,
            enabled: true,
            saved: false,
            elapsed: 0.,
            last: None,
        }
    }
}
