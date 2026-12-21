pub use material_colors::dynamic_color::Variant;
use material_colors::{color::Rgb, dynamic_color::DynamicScheme, scheme::Scheme};
use plico_tree::{Color, Theme, Ui};
use std::sync::LazyLock;

/// Generate once when the seed changes. Seeds use 0xRRGGBB.
pub struct MaterialTheme {
    pub light: Palette,
    pub dark: Palette,
}

impl MaterialTheme {
    pub fn new(seed: u32) -> Self {
        Self::from_seed(seed, Variant::TonalSpot, 0.)
    }

    pub fn from_seed(seed: u32, variant: Variant, contrast: f64) -> Self {
        let contrast = if contrast.is_nan() {
            0.
        } else {
            contrast.clamp(-1., 1.)
        };
        let day = DynamicScheme::by_variant(Rgb::from_u32(seed), &variant, false, Some(contrast));
        let night = day.with_mode(true, contrast);
        Self {
            light: Palette::new(day.into(), false),
            dark: Palette::new(night.into(), true),
        }
    }

    pub fn palette(&self, dark: bool) -> Palette {
        if dark { self.dark } else { self.light }
    }
}

impl Default for MaterialTheme {
    fn default() -> Self {
        Self::new(0x6750a4)
    }
}

/// A scoped set of roles. Return `palette.theme` from TreeView::theme to
/// coordinate ordinary Plico controls with Material components.
#[derive(Clone, Copy)]
pub struct Palette {
    pub theme: Theme,
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,
    pub surface: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub surface_lowest: Color,
    pub surface_low: Color,
    pub surface_container: Color,
    pub surface_high: Color,
    pub surface_highest: Color,
    pub outline: Color,
    pub outline_variant: Color,
    pub error: Color,
}

impl Palette {
    fn new(s: Scheme, dark: bool) -> Self {
        let color = |rgb: Rgb| Color::Literal(rgb.as_u32());
        let mut theme = Theme {
            foreground: s.on_surface.as_u32(),
            muted: s.on_surface_variant.as_u32(),
            accent: s.primary.as_u32(),
            on_accent: s.on_primary.as_u32(),
            focus: s.primary.as_u32(),
            border: s.outline_variant.as_u32(),
            surface: s.surface.as_u32(),
            panel: s.surface_container_lowest.as_u32(),
            control: s.surface_container.as_u32(),
            control_hover: s.surface_container_high.as_u32(),
            control_pressed: s.surface_container_highest.as_u32(),
            selection: s.secondary_container.as_u32(),
            danger: s.error.as_u32(),
            ..if dark { Theme::dark() } else { Theme::light() }
        };
        // Tree-backed menus and pickers inherit Material-sized text and touch targets.
        theme.metrics.font_size = 16;
        theme.metrics.control_height = 48;
        theme.accent_hover = theme.resolve(theme.blend(Color::Accent, Color::OnAccent, 0.08));
        theme.accent_pressed = theme.resolve(theme.blend(Color::Accent, Color::OnAccent, 0.10));
        Self {
            theme,
            primary: color(s.primary),
            on_primary: color(s.on_primary),
            primary_container: color(s.primary_container),
            on_primary_container: color(s.on_primary_container),
            secondary_container: color(s.secondary_container),
            on_secondary_container: color(s.on_secondary_container),
            surface: color(s.surface),
            on_surface: color(s.on_surface),
            on_surface_variant: color(s.on_surface_variant),
            surface_lowest: color(s.surface_container_lowest),
            surface_low: color(s.surface_container_low),
            surface_container: color(s.surface_container),
            surface_high: color(s.surface_container_high),
            surface_highest: color(s.surface_container_highest),
            outline: color(s.outline),
            outline_variant: color(s.outline_variant),
            error: color(s.error),
        }
    }

    /// Background and foreground for selectable cards.
    pub fn container_colors(&self, selected: bool) -> (Color, Color) {
        if selected {
            (self.primary_container, self.on_primary_container)
        } else {
            (self.surface_container, self.on_surface)
        }
    }

    pub fn provide<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        ui.provide(self, body)
    }

    pub fn of(ui: &Ui<'_>) -> Self {
        static DEFAULT: LazyLock<MaterialTheme> = LazyLock::new(MaterialTheme::default);
        ui.env::<Self>()
            .copied()
            .unwrap_or_else(|| DEFAULT.palette(ui.theme().is_dark()))
    }
}
