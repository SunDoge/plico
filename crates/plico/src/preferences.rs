//! Desktop accessibility preferences, following MyGO ui/preferences.go.
//! Source: ee3d4bd9bd741f197de231b9fd9b002e9db55577, MIT; see third_party/.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
/// Accessibility display preferences supplied by the host, not persisted app state.
pub struct DisplayPreferences {
    /// Prefer less non-essential motion.
    pub reduce_motion: bool,
    /// Replace translucent materials with opaque surfaces.
    pub reduce_transparency: bool,
    /// Strengthen semantic borders and secondary text contrast.
    pub high_contrast: bool,
}

impl DisplayPreferences {
    /// Reduced motion without forcing contrast or transparency changes.
    pub const REDUCED_MOTION: Self = Self {
        reduce_motion: true,
        high_contrast: false,
        reduce_transparency: false,
    };
}
