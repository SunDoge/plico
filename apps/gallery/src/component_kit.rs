//! Rust use of the shared component kit; no managed runtime or copied controls.
pub(crate) mod retained;
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, plico::Defaults)]
#[serde(default)]
pub struct ComponentKit {
    #[initial(1)]
    pub page: usize,
    pub pinned: bool,
    #[initial(true)]
    pub notice: bool,
    #[initial(true)]
    pub tag: bool,
    pub animated: bool,
    pub cleared: bool,
    pub section: usize,
    #[initial(1.)]
    pub smoothing: f64,
}
