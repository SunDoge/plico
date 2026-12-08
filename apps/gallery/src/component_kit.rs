//! Rust use of the shared component kit; no managed runtime or copied controls.
pub(crate) mod retained;
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ComponentKit {
    pub page: usize,
    pub pinned: bool,
    pub notice: bool,
    pub tag: bool,
    pub animated: bool,
    pub cleared: bool,
    pub section: usize,
    pub smoothing: f64,
}
impl Default for ComponentKit {
    fn default() -> Self {
        Self {
            page: 1,
            pinned: false,
            notice: true,
            tag: true,
            animated: false,
            cleared: false,
            section: 0,
            smoothing: 1.,
        }
    }
}
