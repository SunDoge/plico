//! Theme options shared by progress and level indicators.
use crate::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressOptions {
    /// Fill from the logical end instead of the start.
    pub reverse: bool,
    pub fill: Color,
    pub track: Color,
}

impl Default for ProgressOptions {
    fn default() -> Self {
        Self {
            reverse: false,
            fill: Color::Accent,
            track: Color::Border,
        }
    }
}

/// The levels at which a meter shows that its value is worse, in the
/// meter's own units. The bar is `Success` colored below them, `Warning`
/// from [`warning`](Self::warning) and `Danger` from
/// [`critical`](Self::critical); a critical level below the warning level
/// makes low values the bad ones, as a battery's.
///
/// `None` leaves that level unused, so `MeterLevels::default()` shows the
/// success color throughout (MyGO passes a nil `*MeterLevels` for none).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeterLevels {
    /// The value from which the meter turns warning colored.
    pub warning: Option<f64>,
    /// The value from which the meter turns danger colored.
    pub critical: Option<f64>,
}

/// Palette and presentation for a meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeterOptions {
    pub normal: Color,
    pub warning: Color,
    pub critical: Color,
    pub track: Color,
    /// Show a visual label and percentage above the track.
    pub show_heading: bool,
}

impl Default for MeterOptions {
    fn default() -> Self {
        Self {
            normal: Color::Success,
            warning: Color::Warning,
            critical: Color::Danger,
            track: Color::Border,
            show_heading: false,
        }
    }
}

impl MeterLevels {
    #[doc(hidden)]
    pub fn color(self, value: f64, colors: MeterOptions) -> Color {
        match (self.warning, self.critical) {
            (Some(warning), Some(critical)) if warning == critical => colors.normal,
            (Some(warning), Some(critical)) if critical < warning => {
                if value <= critical {
                    colors.critical
                } else if value <= warning {
                    colors.warning
                } else {
                    colors.normal
                }
            }
            (_, Some(critical)) if value >= critical => colors.critical,
            (Some(warning), _) if value >= warning => colors.warning,
            _ => colors.normal,
        }
    }
}
