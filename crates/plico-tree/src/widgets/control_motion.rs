//! Style-independent feedback for controls built with button_base and its
//! checkbox and switch counterparts.
use super::Button;
use crate::{Color, Theme, Ui};
use plico::Animation;

/// Foreground opacity over a button surface during hover and press.
#[derive(Clone, Copy, Debug)]
pub struct StateLayer {
    pub hover: f32,
    pub press: f32,
}

impl StateLayer {
    pub const fn new(hover: f32, press: f32) -> Self {
        Self { hover, press }
    }

    /// Precompute paint-only state colors. Use transparent fill for outlined controls.
    pub fn apply<'a>(
        self,
        button: Button<'a>,
        theme: &Theme,
        fill: Color,
        ink: Color,
    ) -> Button<'a> {
        let layer = |opacity: f32| {
            let base_alpha = (theme.resolve_rgba(fill) & 255) as f32 / 255.;
            let alpha = opacity.clamp(0., 1.) * (theme.resolve_rgba(ink) & 255) as f32 / 255.;
            let out = alpha + base_alpha * (1. - alpha);
            if out == 0. {
                return Color::Rgba(0);
            }
            let rgb = theme.resolve(theme.blend(fill, ink, alpha / out));
            Color::Rgba((rgb << 8) | (out * 255.).round() as u32)
        };
        button
            .background(fill)
            .hover_background(layer(self.hover))
            .pressed_background(layer(self.press))
    }

    /// Sample inside a button with track_hover and track_press enabled.
    /// Use for a local halo instead of repainting the whole hit target.
    pub fn opacity(self, ui: &mut Ui<'_>, disabled: bool, motion: Animation) -> f32 {
        let target = if disabled {
            0.
        } else if ui.current_pressed() {
            self.press
        } else if ui.current_hovered() {
            self.hover
        } else {
            0.
        };
        ui.animate_to_keyed("plico.state-layer", target, motion)
            .clamp(0., self.press.max(self.hover).clamp(0., 1.))
    }
}

/// Normalized, interruptible motion for a custom switch face. Call once
/// inside each switch_base(...).track_press().show_children(...) closure.
#[derive(Clone, Copy, Debug)]
pub struct SwitchMotion {
    pub position: f32,
    pub pressure: f32,
}

impl SwitchMotion {
    pub fn sample(ui: &mut Ui<'_>, checked: bool, disabled: bool, motion: Animation) -> Self {
        let pressed = !disabled && ui.current_pressed();
        let position = ui.animate_to_keyed("plico.switch-position", f32::from(checked), motion);
        let pressure = ui.animate_to_keyed("plico.switch-pressure", f32::from(pressed), motion);
        Self {
            position: position.clamp(0., 1.),
            pressure: pressure.clamp(0., 1.),
        }
    }

    /// Center of a circular thumb along a horizontal capsule track.
    pub fn center_x(self, width: f32, height: f32) -> f32 {
        let travel = (width - height).max(0.);
        width * 0.5 + (self.position - 0.5) * travel
    }

    pub fn diameter(self, off: f32, on: f32, pressed: f32) -> f32 {
        let rest = off + (on - off) * self.position;
        rest + (pressed - rest) * self.pressure
    }
}
