use plico_tree::{
    prelude::*,
    widgets::{BoundGlass, Button},
};

/// Context for controls. A toolbar owns the glass material. A nested
/// content scope explicitly ends it, even when the content is a popup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceRole {
    #[default]
    Content,
    Sidebar,
    Toolbar,
    OverGlass,
}

#[derive(Clone, Copy)]
struct Surface {
    role: SurfaceRole,
    glass: Option<BoundGlass>,
}

impl SurfaceRole {
    pub fn current(ui: &Ui) -> Self {
        ui.env::<Surface>().map_or(Self::Content, |s| s.role)
    }

    pub fn show<R>(self, ui: &mut Ui, children: impl FnOnce(&mut Ui) -> R) -> R {
        ui.provide(
            Surface {
                role: self,
                glass: None,
            },
            children,
        )
    }
}

/// Set the toolbar material for descendants without adding a layout node.
#[must_use]
pub struct ToolbarSurface(BoundGlass);

pub fn toolbar_surface(glass: LiquidGlass) -> ToolbarSurface {
    ToolbarSurface(BoundGlass::new(glass))
}

impl ToolbarSurface {
    pub fn show<R>(self, ui: &mut Ui, children: impl FnOnce(&mut Ui) -> R) -> R {
        let prefs = ui.display_preferences();
        if !self.0.value().enabled || prefs.high_contrast || prefs.reduce_transparency {
            return SurfaceRole::Toolbar.show(ui, children);
        }
        ui.provide(
            Surface {
                role: SurfaceRole::OverGlass,
                glass: Some(self.0),
            },
            children,
        )
    }
}

/// A surface-aware quiet action. Keep tint translucent so a glass control
/// doesn't acquire a second opaque face. Press and hover share its silhouette.
pub fn action_style<'a>(ui: &Ui, base: Button<'a>, size: crate::ControlSize) -> Button<'a> {
    let surface = ui.env::<Surface>();
    let role = surface.map_or(SurfaceRole::Content, |s| s.role);
    let base = match role {
        SurfaceRole::Toolbar | SurfaceRole::OverGlass => base.radius(size.height() / 2.),
        SurfaceRole::Content | SurfaceRole::Sidebar => base.radius(size.radius()),
    };
    let prefs = ui.display_preferences();
    if prefs.high_contrast {
        return base
            .border(1., Color::Foreground)
            .background(Color::Panel)
            .hover_background(Color::Selection)
            .pressed_background(Color::ControlPressed);
    }
    let theme = ui.theme();
    let tint = |alpha| {
        theme.with_alpha(
            if theme.is_dark() {
                Color::Literal(0xffffff)
            } else {
                Color::Literal(0)
            },
            alpha,
        )
    };
    if !prefs.reduce_transparency && role == SurfaceRole::OverGlass {
        let base = base
            .background(tint(0.07))
            .hover_background(tint(0.10))
            .pressed_background(tint(0.13));
        if let Some(material) = surface.and_then(|s| s.glass) {
            return base.bound_material(material);
        }
        return base;
    }
    base.background(Color::Rgba(0))
        .hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed)
}
