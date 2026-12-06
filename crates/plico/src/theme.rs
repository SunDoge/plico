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
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Metrics {
    pub spacing: u16,
    pub radius: u16,
    pub font_size: u16,
    pub label_size: u16,
    pub title_size: u16,
    pub control_height: u16,
    pub interaction_ms: u16,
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
        spacing: 4,
        radius: 10,
        font_size: 13,
        label_size: 12,
        title_size: 28,
        control_height: 36,
        interaction_ms: 140,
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
        self.control_height.saturating_sub(6)
    }
    pub const fn control_medium(self) -> u16 {
        self.control_height
    }
    pub const fn control_large(self) -> u16 {
        self.control_height.saturating_add(8)
    }
    /// Vertical inset for buttons and fields at the active desktop density.
    pub(crate) fn control_padding_y(self) -> f32 {
        f32::from(self.spacing) * if self.control_height <= 30 { 1. } else { 1.5 }
    }
    pub(crate) fn apply_control_frame(self, style: &mut crate::Style) {
        style.min_height = Some(f32::from(self.control_height));
        style.radius = f32::from(self.radius);
        style.transition_ms = self.interaction_ms;
        style.padding = 0.;
        style.padding_y = Some(self.control_padding_y());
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
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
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
        Self {
            foreground: 0x18181b,
            surface: 0xf8f8fa,
            accent: 0x2563eb,
            inactive_accent: None,
            on_accent: 0xffffff,
            muted: 0x686870,
            panel: 0xffffff,
            control: 0xf4f4f5,
            selection: 0xdce7fc,
            border: 0xe1e1e6,
            control_hover: 0xe9e9ec,
            control_pressed: 0xdddde1,
            accent_hover: 0x1d4ed8,
            accent_pressed: 0x1e40af,
            focus: 0x87a9f4,
            info: 0x1d4ed8,
            success: 0x16a34a,
            warning: 0xd97706,
            danger: 0xdc2626,
            metrics: Metrics::default(),
        }
    }
}
impl Theme {
    pub(crate) fn emphasizes_primary(self, window_active: bool) -> bool {
        window_active || self.inactive_accent == Some(self.accent)
    }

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
        Self::default()
    }
    /// Whether the window surface reads as dark, using sRGB luminance weights.
    pub fn is_dark(self) -> bool {
        let [r, g, b] = [16, 8, 0].map(|shift| ((self.surface >> shift) & 255) as f32);
        0.2126 * r + 0.7152 * g + 0.0722 * b < 128.
    }
    pub fn dark() -> Self {
        Self {
            foreground: 0xf4f4f5,
            surface: 0x171719,
            accent: 0x3b82f6,
            inactive_accent: None,
            on_accent: 0x0b1020,
            muted: 0xa1a1aa,
            panel: 0x202023,
            control: 0x28282c,
            selection: 0x264273,
            border: 0x39393f,
            control_hover: 0x323236,
            control_pressed: 0x3c3c41,
            accent_hover: 0x60a5fa,
            accent_pressed: 0x427fea,
            focus: 0x436da1,
            info: 0x93c5fd,
            success: 0x22c55e,
            warning: 0xf59e0b,
            danger: 0xef4444,
            metrics: Metrics::default(),
        }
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
        let [r, g, b, a] = self.resolve_rgba(color).to_be_bytes();
        let next = (f32::from(a) * alpha.clamp(0., 1.)).round().clamp(0., 255.) as u8;
        Color::rgba(r, g, b, next)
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
    use crate::{Changes, Engine, StyleProperties, prelude::*};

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

    #[test]
    fn border_alpha_invalidates_paint_and_builders_set_fixed_size_and_secondary() {
        let mut engine = Engine::default();
        engine
            .frame(|ui| {
                column(ui)
                    .square(32.)
                    .border(1., Color::Accent)
                    .border_alpha(0.3)
                    .end();
                button(ui).text("Clear").secondary().fixed_size(88., 28.);
            })
            .unwrap();
        let children: Vec<_> = engine.node(engine.root()).unwrap().children.to_vec();
        let box_style = engine.node(children[0]).unwrap().style;
        assert_eq!(box_style.width, Some(32.));
        assert_eq!(box_style.min_width, Some(32.));
        assert_eq!(box_style.max_width, Some(32.));
        assert_eq!(box_style.height, Some(32.));
        assert_eq!(box_style.min_height, Some(32.));
        assert_eq!(box_style.max_height, Some(32.));
        assert_eq!(box_style.shrink, 0.);
        assert_eq!(box_style.border_alpha, 0.3);
        assert!(box_style.valid());

        let mut changed = box_style;
        changed.border_alpha = 0.6;
        let diff = changed.diff(box_style);
        assert!(diff.changes.contains(Changes::PAINT));
        assert!(diff.properties.contains(StyleProperties::BORDER_COLOR));

        let btn_style = engine.node(children[1]).unwrap().style;
        assert_eq!(btn_style.background, Some(Color::Control));
        assert_eq!(btn_style.border_width, 1.);
        assert_eq!(btn_style.border_color, Color::Border);
        assert_eq!(btn_style.width, Some(88.));
        assert_eq!(btn_style.height, Some(28.));
    }

    #[test]
    fn per_corner_radii_per_side_borders_gradients_and_typography_presets_invalidate_properly() {
        let mut engine = Engine::default();
        let mut theme = Theme::light();
        theme.metrics.title_size = 32;
        engine.set_theme(theme);
        engine
            .frame(|ui| {
                column(ui)
                    .radius_left(10.)
                    .border_bottom(2., Color::Danger)
                    .border_right(1., Color::Border)
                    .background_gradient(180., Color::Panel, Color::Surface)
                    .end();
                text(ui, "Hero").hero();
                text(ui, "Code").mono().line_height(1.5).letter_spacing(0.4);
                text(ui, "Section").overline();
                button(ui).text("Delete").danger();
                text(ui, "Title").title();
                button(ui)
                    .text("Restore uniform border")
                    .border_top(4., Color::Danger)
                    .border(2., Color::Border);
            })
            .unwrap();
        let children: Vec<_> = engine.node(engine.root()).unwrap().children.to_vec();

        let panel = engine.node(children[0]).unwrap().style;
        assert_eq!(panel.corner_radii, Some(CornerRadii::left(10.)));
        assert_eq!(panel.resolved_border_widths(), [0., 1., 2., 0.]);
        assert!(panel.has_border());
        assert!(panel.background_gradient.is_some());
        assert!(panel.valid());

        let mut panel_next = panel;
        panel_next.corner_radii = Some(CornerRadii::top(10.));
        assert!(panel_next.diff(panel).changes.contains(Changes::PAINT));

        let mut border_next = panel;
        border_next.border_edges = Some([1., 1., 2., 0.]);
        let border_diff = border_next.diff(panel);
        assert!(border_diff.changes.contains(Changes::LAYOUT));
        assert!(border_diff.changes.contains(Changes::PAINT));
        assert_eq!(
            panel.border_edge_colors,
            Some([None, Some(Color::Border), Some(Color::Danger), None])
        );
        let mut recolored = panel;
        recolored.set_border_side(2, 2., Color::Success);
        let diff = recolored.diff(panel);
        assert_eq!(diff.changes, Changes::PAINT);
        assert!(diff.properties.contains(StyleProperties::BORDER_COLOR));

        let mut grad_next = panel;
        grad_next.background_gradient =
            Some(LinearGradient::new(90., Color::Panel, Color::Surface));
        assert!(grad_next.diff(panel).changes.contains(Changes::PAINT));

        let hero = engine.node(children[1]).unwrap().style;
        assert!(hero.font_size > Theme::light().metrics.font_size);
        assert_eq!(hero.font_weight, 700);
        assert_eq!(hero.line_height, Some((1.15, true)));
        assert!(hero.letter_spacing < 0.);

        let mono = engine.node(children[2]).unwrap().style;
        assert_eq!(mono.font_family, FontFamily::Monospace);
        assert!(mono.tabular_nums);
        assert_eq!(mono.line_height, Some((1.5, true)));
        assert_eq!(mono.letter_spacing, 0.4);
        let mut mono_next = mono;
        mono_next.tabular_nums = false;
        assert!(mono_next.diff(mono).changes.contains(Changes::MEASURE));

        let overline = engine.node(children[3]).unwrap().style;
        assert_eq!(overline.foreground, Color::Muted);
        assert!(overline.letter_spacing > 0.);

        let danger = engine.node(children[4]).unwrap().style;
        assert_eq!(danger.background, Some(Color::Danger));
        assert_eq!(danger.foreground, Color::OnAccent);

        let title = engine.node(children[5]).unwrap().style;
        assert_eq!(title.font_size, 32);
        assert!(hero.font_size > title.font_size);

        let uniform = engine.node(children[6]).unwrap().style;
        assert_eq!(uniform.resolved_border_widths(), [2.; 4]);
        assert_eq!(uniform.border_color, Color::Border);
        assert_eq!(uniform.border_edge_colors, None);
    }
}
