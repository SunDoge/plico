use crate::{Palette, Type};
use plico::{BoxShadow, SvgAsset};
use plico_tree::prelude::*;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Filled,
    Tonal,
    Outlined,
    Elevated,
    Text,
}

#[derive(Default, Clone, Copy)]
pub enum ButtonSize {
    ExtraSmall,
    #[default]
    Small,
    Medium,
    Large,
    ExtraLarge,
}

struct Metrics {
    height: f32,
    padding: f32,
    gap: f32,
    icon: f32,
    border: f32,
    square_radius: f32,
    label: Type,
}

impl ButtonSize {
    fn metrics(self) -> Metrics {
        let (height, padding, gap, icon, border, square_radius, label) = match self {
            Self::ExtraSmall => (32., 12., 4., 20., 1., 12., Type::LabelLarge),
            Self::Small => (40., 16., 8., 20., 1., 12., Type::LabelLarge),
            Self::Medium => (56., 24., 8., 24., 1., 16., Type::TitleMedium),
            Self::Large => (96., 48., 12., 32., 2., 28., Type::HeadlineSmall),
            Self::ExtraLarge => (136., 64., 16., 40., 3., 28., Type::HeadlineLarge),
        };
        Metrics {
            height,
            padding,
            gap,
            icon,
            border,
            square_radius,
            label,
        }
    }
}

fn raised() -> Elevation {
    Elevation {
        contact: Some(BoxShadow {
            color: Color::Literal(0),
            offset_x: 0.,
            offset_y: 1.,
            blur: 3.,
            spread: 0.,
            opacity: 0.20,
        }),
        ambient: None,
    }
}

#[must_use]
pub struct Button<'a> {
    label: &'a str,
    variant: ButtonVariant,
    size: ButtonSize,
    icon: Option<&'a SvgAsset>,
    icon_only: bool,
    square: bool,
    disabled: bool,
}

pub fn button(label: &str) -> Button<'_> {
    Button {
        label,
        variant: ButtonVariant::Filled,
        size: ButtonSize::Small,
        icon: None,
        icon_only: false,
        square: false,
        disabled: false,
    }
}

/// The label is the accessible name even when only the icon is visible.
pub fn icon_button<'a>(label: &'a str, asset: &'a SvgAsset) -> Button<'a> {
    Button {
        icon_only: true,
        ..button(label).icon(asset)
    }
}

impl<'a> Button<'a> {
    plico::builder_setters! {
        disabled(disabled: bool);
        size(size: ButtonSize);
        square() => square = true;
        variant(variant: ButtonVariant);
        icon(asset: &'a SvgAsset) => icon = Some(asset);
    }
}

impl Component for Button<'_> {
    type Response = Response;

    fn show(self, ui: &mut Ui<'_>) -> Response {
        use ButtonVariant::*;
        let p = Palette::of(ui);
        let m = self.size.metrics();
        let (mut bg, mut fg) = match self.variant {
            Filled => (p.primary, p.on_primary),
            Tonal => (p.secondary_container, p.on_secondary_container),
            Elevated => (p.surface_low, p.primary),
            Outlined | Text => (Color::Rgba(0), p.primary),
        };
        let transparent = matches!(self.variant, Outlined | Text);
        if self.disabled {
            fg = p.theme.with_alpha(p.on_surface, 0.38);
            if !transparent {
                bg = p.theme.with_alpha(p.on_surface, 0.12);
            }
        }
        let mut base = crate::ACTION_LAYER
            .apply(button_base(self.label), &p.theme, bg, fg)
            .disabled(self.disabled)
            .center()
            .shrink(0.)
            .gap(m.gap)
            .focus_ring_color(p.primary);
        base = if self.square {
            base.height(m.height).radius(m.square_radius)
        } else {
            base.capsule(m.height)
        };
        base = if self.icon_only {
            base.width(m.height)
        } else {
            base.padding_x(m.padding)
        };
        if self.variant == Outlined {
            let stroke = if self.disabled {
                p.theme.with_alpha(p.on_surface, 0.12)
            } else {
                p.outline
            };
            base = base.border(m.border, stroke);
        } else if self.variant == Elevated && !self.disabled {
            base = base.elevation(raised());
        }
        base.clip(true)
            .show_children(ui, |ui| {
                crate::ripple(ui);
                if let Some(asset) = self.icon {
                    let size = if self.icon_only && matches!(self.size, ButtonSize::Small) {
                        24.
                    } else {
                        m.icon
                    };
                    icon(asset).size(size, size).color(fg).show(ui);
                }
                if !self.icon_only {
                    m.label
                        .text(self.label)
                        .color(fg)
                        .semantic_hidden()
                        .show(ui);
                }
            })
            .response
    }
}

#[derive(Default, Clone, Copy)]
pub enum Card {
    #[default]
    Filled,
    Elevated,
    Outlined,
}

pub fn card() -> Card {
    Card::Filled
}

impl Card {
    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let p = Palette::of(ui);
        let base = column()
            .width_full()
            .shrink(0.)
            .padding(16.)
            .gap(12.)
            .radius(12.);
        let panel = match self {
            Self::Filled => base.background(p.surface_highest),
            Self::Elevated => base.background(p.surface_low).elevation(raised()),
            Self::Outlined => base.background(p.surface).border(1., p.outline_variant),
        };
        panel.show(ui, body).inner
    }
}

/// Floating action button. Place in an overlay row to float above scrollable content.
pub fn fab<'a>(label: &'a str, asset: &'a SvgAsset) -> impl Component<Response = Response> + 'a {
    floating_action(label, asset, false)
}

pub fn extended_fab<'a>(
    label: &'a str,
    asset: &'a SvgAsset,
) -> impl Component<Response = Response> + 'a {
    floating_action(label, asset, true)
}

fn floating_action<'a>(
    label: &'a str,
    asset: &'a SvgAsset,
    extended: bool,
) -> impl Component<Response = Response> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        let base = crate::ACTION_LAYER
            .apply(
                button_base(label),
                &p.theme,
                p.primary_container,
                p.on_primary_container,
            )
            .height(56.)
            .radius(16.)
            .center()
            .gap(12.)
            .shrink(0.)
            .clip(true)
            .elevation(raised());
        let base = if extended {
            base.padding_x(20.)
        } else {
            base.width(56.)
        };
        base.show_children(ui, |ui| {
            crate::ripple(ui);
            icon(asset)
                .size(24., 24.)
                .color(p.on_primary_container)
                .show(ui);
            if extended {
                Type::LabelLarge
                    .text(label)
                    .color(p.on_primary_container)
                    .semantic_hidden()
                    .show(ui);
            }
        })
        .response
    })
}
