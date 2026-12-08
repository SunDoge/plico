//! A dense CI workspace based on CUI's README component showcase.
//!
//! The composition and visual proportions follow CUI revision
//! 6e6b35326f655405822fcf863fac0d3bb35bb787. The implementation only uses
//! Plico's public widget and layout API, so this page doubles as a composition
//! and deterministic-capture test rather than importing CUI code.

pub(crate) mod retained;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CuiShowcase {
    pub platform: usize,
    pub runner_name: String,
    pub address: String,
    pub token_visible: bool,
    pub build_fails: bool,
    pub build_recovers: bool,
    pub nightly_report: bool,
    pub selected_day: usize,
    pub selected_slot: usize,
    pub release_url: String,
    pub release_access: usize,
    pub coverage_floor: f64,
    pub matrix: [bool; 6],
}

impl Default for CuiShowcase {
    fn default() -> Self {
        Self {
            platform: 0,
            runner_name: "linux-arm64-02".into(),
            address: "ssh://10.0.4.17:22".into(),
            token_visible: false,
            build_fails: true,
            build_recovers: false,
            nightly_report: true,
            selected_day: 17,
            selected_slot: 1,
            release_url: "https://kiln.app/r/2.4.0-rc.2".into(),
            release_access: 1,
            coverage_floor: 80.,
            matrix: [true, false, true, true, false, false],
        }
    }
}
