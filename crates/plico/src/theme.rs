// Interaction colors follow MyGO ui/theme.go at
// 9b26576752f47b8334b67ed60bd4ce0f663cc6de. Default geometry and surface
// discipline adapt CUI's design system at
// 6e6b35326f655405822fcf863fac0d3bb35bb787. Both are MIT; see licenses/.
use crate::Color;

/// Semantic color for status and feedback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
}
impl Tone {
    pub const fn color(self) -> Color {
        match self {
            Self::Neutral => Color::Muted,
            Self::Info => Color::Info,
            Self::Success => Color::Success,
            Self::Warning => Color::Warning,
            Self::Danger => Color::Danger,
        }
    }
}

/// Shared component measurements. A copy belongs to the theme, not to each widget.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Metrics {
    /// Use the desktop control proportions and raised faces from plico-ui.
    pub desktop_chrome: bool,
    pub spacing: u16,
    pub radius: u16,
    pub font_size: u16,
    pub label_size: u16,
    pub title_size: u16,
    pub control_height: u16,
    /// Shared header, outline and minimum data-row pitch, in logical points.
    pub collection_row_height: u16,
    pub interaction_ms: u16,
    /// Uniform scale of a hidden panel. One preserves the default slide.
    pub overlay_start_scale: f32,
    /// Distance in logical pixels a popup travels from its anchor.
    pub popup_slide: f32,
    /// Duration of field border and ring transitions, zero for instant focus.
    pub field_focus_ms: u16,
    /// Hover delay in milliseconds. Zero uses 600 ms, negative shows immediately.
    pub tooltip_delay_ms: i32,
    /// Keyboard focus ring width in logical pixels. Nonpositive values use two pixels.
    pub focus_ring_width: f32,
    /// Gap from the control edge to the inner edge of the ring. May be negative.
    pub focus_ring_offset: f32,
}
impl Default for Metrics {
    fn default() -> Self {
        if cfg!(target_os = "macos") {
            Self::macos()
        } else {
            Self::STANDARD
        }
    }
}
impl Metrics {
    const STANDARD: Self = Self {
        desktop_chrome: false,
        spacing: 4,
        radius: 10,
        font_size: 13,
        label_size: 12,
        title_size: 28,
        control_height: 36,
        collection_row_height: 28,
        interaction_ms: 140,
        overlay_start_scale: 1.,
        popup_slide: 0.,
        field_focus_ms: 0,
        tooltip_delay_ms: 0,
        focus_ring_width: 2.,
        focus_ring_offset: 1.,
    };

    /// Desktop metrics for macOS, in logical points. Also useful for previews.
    /// MyGO (2b2ff53d) pairs 13-point text with a six-point corner radius
    /// and six-point vertical padding. The shared 32-point minimum keeps
    /// buttons and fields aligned even when their border widths differ.
    pub const fn macos() -> Self {
        Self {
            radius: 6,
            control_height: 32,
            ..Self::STANDARD
        }
    }

    pub fn resolved_focus_ring_width(self) -> f32 {
        if self.focus_ring_width.is_finite() && self.focus_ring_width > 0. {
            self.focus_ring_width
        } else {
            2.
        }
    }

    /// Dense controls retain the 4-point grid and the same visual hierarchy.
    pub fn compact() -> Self {
        Self {
            radius: 8,
            font_size: 12,
            label_size: 11,
            title_size: 24,
            control_height: 30,
            ..Self::STANDARD
        }
    }
    /// Limit implicit vertical insets when the theme requests dense controls.
    /// Keep room for a native line box and borders. Explicit padding wins.
    pub fn control_inset(self, preferred: f32) -> f32 {
        self.nested_control_inset(preferred, 1.)
    }

    /// The track, border and label share a single vertical budget. Reserve
    /// six points above the nominal type size for ascent and descent.
    /// A taller measured label is still free to grow the row.
    pub fn nested_control_inset(self, preferred: f32, outer: f32) -> f32 {
        let line = self.font_size.saturating_add(6);
        let available = f32::from(self.control_height.saturating_sub(line)) * 0.5;
        preferred.min((available - outer).max(0.))
    }

    /// Room inside a control after its frame or track has been applied.
    pub fn control_interior(self, inset: f32) -> f32 {
        (f32::from(self.control_height) - inset * 2.).max(0.)
    }
    pub const fn space(self, units: u16) -> u16 {
        self.spacing.saturating_mul(units)
    }
    /// Radius for menus, popovers and nested panels.
    pub const fn panel_radius(self) -> u16 {
        self.radius.saturating_add(self.spacing)
    }
    /// Radius for cards, dialogs and sheets.
    pub const fn surface_radius(self) -> u16 {
        self.radius.saturating_add(self.spacing.saturating_mul(2))
    }
    /// A concentric inner radius after inset content by `padding` points.
    pub const fn inset_radius(self, outer: u16, padding: u16) -> u16 {
        outer.saturating_sub(padding)
    }
    /// Small, medium and large controls form the 30/36/44 default scale.
    pub const fn control_small(self) -> u16 {
        self.control_height
            .saturating_sub(if self.control_height <= 28 { 4 } else { 6 })
    }
    pub const fn control_medium(self) -> u16 {
        self.control_height
    }
    pub const fn control_large(self) -> u16 {
        self.control_height
            .saturating_add(if self.control_height <= 24 { 4 } else { 8 })
    }

    /// Even icon sizes stay aligned to physical-pixel grids at common scales.
    pub const fn icon_small(self) -> u16 {
        14
    }
    pub const fn icon_medium(self) -> u16 {
        16
    }
    pub const fn icon_large(self) -> u16 {
        18
    }
    /// Icon size paired with the active control density.
    pub const fn control_icon(self) -> u16 {
        if self.control_height <= 30 {
            self.icon_small()
        } else if self.control_height >= 44 {
            self.icon_large()
        } else {
            self.icon_medium()
        }
    }
}

/// Semantic colors and measurements shared by default and application components.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Theme {
    pub foreground: u32,
    pub surface: u32,
    pub accent: u32,
    /// Accent for an inactive window. Set it equal to `accent` to keep
    /// primary buttons emphasized when the window is inactive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inactive_accent: Option<u32>,
    pub on_accent: u32,
    pub muted: u32,
    pub panel: u32,
    pub control: u32,
    pub selection: u32,
    pub border: u32,
    pub control_hover: u32,
    pub control_pressed: u32,
    pub accent_hover: u32,
    pub accent_pressed: u32,
    pub focus: u32,
    /// Informational content; see [`Color::Info`].
    pub info: u32,
    /// Good or complete state; see [`Color::Success`].
    pub success: u32,
    /// Attention state; see [`Color::Warning`].
    pub warning: u32,
    /// Critical state; see [`Color::Danger`].
    pub danger: u32,
    pub metrics: Metrics,
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    /// Follow native contrast preferences without accumulating adjustments.
    /// MyGO ui/preferences.go uses 45% foreground for borders and 40% for
    /// secondary text. Plico's focus token is already opaque.
    pub fn follow_preferences(mut self, preferences: crate::DisplayPreferences) -> Self {
        if preferences.high_contrast {
            let mix = |color: u32, percent: u32| -> u32 {
                [0, 8, 16].into_iter().fold(0, |rgb, shift| {
                    let from = (color >> shift) & 255;
                    let to = (self.foreground >> shift) & 255;
                    rgb | (((from * (100 - percent) + to * percent + 50) / 100) << shift)
                })
            };
            self.border = mix(self.border, 45);
            self.muted = mix(self.muted, 40);
        }
        self
    }
    pub fn light() -> Self {
        Self::from_dark(false)
    }

    /// Select colors from (light, dark) pairs. Use one selector per palette
    /// so both values for a role live together, including for custom themes.
    pub fn color_pair<T>(dark: bool) -> impl Fn(T, T) -> T {
        move |day, night| if dark { night } else { day }
    }

    /// Choose the standard palette for the host's dark-mode preference.
    pub fn from_dark(dark: bool) -> Self {
        let color = Self::color_pair(dark);
        Self {
            foreground: color(0x18181b, 0xf4f4f5),
            surface: color(0xf8f8fa, 0x171719),
            accent: color(0x2563eb, 0x3b82f6),
            inactive_accent: None,
            on_accent: color(0xffffff, 0x0b1020),
            muted: color(0x686870, 0xa1a1aa),
            panel: color(0xffffff, 0x202023),
            control: color(0xf4f4f5, 0x28282c),
            selection: color(0xdce7fc, 0x264273),
            border: color(0xe1e1e6, 0x39393f),
            control_hover: color(0xe9e9ec, 0x323236),
            control_pressed: color(0xdddde1, 0x3c3c41),
            accent_hover: color(0x1d4ed8, 0x60a5fa),
            accent_pressed: color(0x1e40af, 0x427fea),
            focus: color(0x87a9f4, 0x436da1),
            info: color(0x1d4ed8, 0x93c5fd),
            success: color(0x16a34a, 0x22c55e),
            warning: color(0xd97706, 0xf59e0b),
            danger: color(0xdc2626, 0xef4444),
            metrics: Metrics::default(),
        }
    }

    /// Whether the window surface reads as dark, using sRGB luminance weights.
    pub fn is_dark(self) -> bool {
        self.surface_brightness() < 128.
    }

    pub(crate) fn surface_brightness(&self) -> f32 {
        let [_, r, g, b] = self.surface.to_be_bytes().map(f32::from);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub(crate) fn shader_rgb(&self, color: Color) -> [f32; 3] {
        let [r, g, b, _] = self.resolve_rgba(color).to_be_bytes();
        [r, g, b].map(|value| f32::from(value) / 255.)
    }
    pub fn dark() -> Self {
        Self::from_dark(true)
    }
    pub fn same_colors(mut self, other: Self) -> bool {
        self.metrics = other.metrics;
        self == other
    }
    /// WCAG contrast ratio for two opaque sRGB colors resolved against this theme.
    pub fn contrast_ratio(self, a: Color, b: Color) -> f64 {
        fn luminance(rgb: u32) -> f64 {
            let [r, g, b] = [16, 8, 0].map(|shift| {
                let channel = f64::from((rgb >> shift) & 255) / 255.;
                if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        let a = luminance(self.resolve(a));
        let b = luminance(self.resolve(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Blend `from` toward `to` by `amount` in `0..=1`, resolving both tokens
    /// against this theme (MyGO's `Color.Mix`). Useful for derived control
    /// borders without adding another theme token.
    pub fn blend(self, from: Color, to: Color, amount: f32) -> Color {
        let amount = amount.clamp(0., 1.);
        let (from, to) = (self.resolve_rgba(from), self.resolve_rgba(to));
        let mix = |shift: u32| {
            let from = ((from >> shift) & 255) as f32;
            let to = ((to >> shift) & 255) as f32;
            (from + (to - from) * amount).round().clamp(0., 255.) as u32
        };
        Color::rgba(mix(24) as u8, mix(16) as u8, mix(8) as u8, mix(0) as u8)
    }
    /// Resolve any color (literal or semantic token) and scale its alpha by
    /// `alpha` in `0..=1`.
    pub fn with_alpha(self, color: Color, alpha: f32) -> Color {
        Color::Rgba(self.resolve_rgba(color)).with_alpha(alpha)
    }
    /// Derive a soft, dark-mode-aware tinted surface from any semantic or
    /// literal color (for badges, callouts, and subtle highlights).
    pub fn subtle(self, color: Color) -> Color {
        let amount = if self.is_dark() { 0.22 } else { 0.12 };
        self.blend(Color::Panel, color, amount)
    }
    /// Derive a soft, dark-mode-aware tinted hairline border from any semantic
    /// or literal color.
    pub fn subtle_border(self, color: Color) -> Color {
        let amount = if self.is_dark() { 0.38 } else { 0.28 };
        self.blend(Color::Border, color, amount)
    }
    /// Resolve an sRGB color to packed `0xRRGGBBAA`.
    pub const fn resolve_rgba(self, color: Color) -> u32 {
        match color {
            Color::Rgba(value) => value,
            _ => (self.resolve(color) << 8) | 255,
        }
    }
    /// Resolve the RGB channels to packed `0xRRGGBB`.
    pub const fn resolve(self, color: Color) -> u32 {
        match color {
            Color::Literal(v) => v,
            Color::Rgba(v) => v >> 8,
            Color::Foreground => self.foreground,
            Color::Surface => self.surface,
            Color::Accent => self.accent,
            Color::OnAccent => self.on_accent,
            Color::Muted => self.muted,
            Color::Panel => self.panel,
            Color::Control => self.control,
            Color::Selection => self.selection,
            Color::Border => self.border,
            Color::ControlHover => self.control_hover,
            Color::ControlPressed => self.control_pressed,
            Color::AccentHover => self.accent_hover,
            Color::AccentPressed => self.accent_pressed,
            Color::Focus => self.focus,
            Color::Info => self.info,
            Color::Success => self.success,
            Color::Warning => self.warning,
            Color::Danger => self.danger,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_and_theme_alpha_and_subtle_helpers_work_in_light_and_dark() {
        let light = Theme::light();
        let dark = Theme::dark();

        assert_eq!(
            Color::Literal(0x2563eb).with_alpha(0.5),
            Color::rgba(0x25, 0x63, 0xeb, 128)
        );
        assert_eq!(
            Color::rgba(0x25, 0x63, 0xeb, 200).with_alpha(0.5),
            Color::rgba(0x25, 0x63, 0xeb, 100)
        );
        assert_eq!(
            light.with_alpha(Color::Accent, 0.25),
            Color::rgba(0x25, 0x63, 0xeb, 64)
        );

        for theme in [light, dark] {
            let subtle = theme.subtle(Color::Warning);
            assert_ne!(theme.resolve(subtle), theme.panel);
            assert_ne!(theme.resolve(subtle), theme.warning);
            let subtle_border = theme.subtle_border(Color::Accent);
            assert_ne!(theme.resolve(subtle_border), theme.border);
            assert_ne!(theme.resolve(subtle_border), theme.accent);
        }
    }
}
