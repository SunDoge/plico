use crate::{Palette, Type};
use plico::{Animation, icons};
use plico_tree::prelude::*;

#[derive(Clone, Copy)]
enum Kind {
    Switch,
    Checkbox,
    Chip,
}

#[must_use]
pub struct Toggle<'a> {
    label: &'a str,
    value: &'a mut bool,
    kind: Kind,
    disabled: bool,
}

pub fn checkbox<'a>(label: &'a str, value: &'a mut bool) -> Toggle<'a> {
    Toggle {
        label,
        value,
        kind: Kind::Checkbox,
        disabled: false,
    }
}

pub fn switch<'a>(label: &'a str, value: &'a mut bool) -> Toggle<'a> {
    Toggle {
        kind: Kind::Switch,
        ..checkbox(label, value)
    }
}

pub fn filter_chip<'a>(label: &'a str, value: &'a mut bool) -> Toggle<'a> {
    Toggle {
        kind: Kind::Chip,
        ..checkbox(label, value)
    }
}

impl Toggle<'_> {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Component for Toggle<'_> {
    type Response = bool;

    fn show(self, ui: &mut Ui<'_>) -> bool {
        let p = Palette::of(ui);
        let on = *self.value;
        let is_chip = matches!(self.kind, Kind::Chip);
        let mut ink = if is_chip && on {
            p.on_secondary_container
        } else {
            p.on_surface
        };
        if self.disabled {
            ink = p.theme.with_alpha(p.on_surface, 0.38);
        }
        let role = if is_chip {
            Type::LabelLarge
        } else {
            Type::BodyLarge
        };
        let base = match self.kind {
            Kind::Switch => switch_base(self.label, on).gap(12.),
            Kind::Checkbox => checkbox_base(self.label, on).gap(4.),
            Kind::Chip => checkbox_base(self.label, on).padding_x(12.).gap(8.),
        };
        let base = if is_chip {
            let chip = base.height(32.).radius(8.);
            let (chip, fill) = if on {
                let fill = if self.disabled {
                    p.theme.with_alpha(p.on_surface, 0.12)
                } else {
                    p.secondary_container
                };
                (chip, fill)
            } else {
                (chip.border(1., p.outline_variant), Color::Rgba(0))
            };
            crate::ACTION_LAYER.apply(chip, &p.theme, fill, ink)
        } else {
            base.min_height(40.).radius(20.).track_hover().track_press()
        };
        let changed = base
            .disabled(self.disabled)
            .align(Align::Center)
            .focus_ring_color(p.primary)
            .show_children(ui, |ui| {
                match self.kind {
                    Kind::Switch => switch_face(ui, p, on, self.disabled),
                    Kind::Checkbox => check_face(ui, p, on, self.disabled),
                    Kind::Chip if on => icon(&icons::CHECK).size(18., 18.).color(ink).show(ui),
                    Kind::Chip => {}
                }
                role.text(self.label).color(ink).semantic_hidden().show(ui);
            })
            .clicked();
        if changed {
            *self.value = !on;
            ui.request_rebuild();
        }
        changed
    }
}

fn switch_face(ui: &mut Ui<'_>, p: Palette, on: bool, disabled: bool) {
    let motion = plico_tree::widgets::SwitchMotion::sample(ui, on, disabled, Animation::SNAPPY);
    let t = motion.position;
    let size = motion.diameter(16., 24., 28.);
    let center = motion.center_x(52., 32.);
    let halo = p.theme.with_alpha(
        if on { p.primary } else { p.on_surface },
        crate::HALO.opacity(ui, disabled, Animation::SNAPPY),
    );
    let track = if disabled {
        p.theme.with_alpha(p.on_surface, 0.12)
    } else {
        p.theme.blend(p.surface_highest, p.primary, t)
    };
    let thumb = if disabled {
        if on {
            p.surface
        } else {
            p.theme.with_alpha(p.on_surface, 0.38)
        }
    } else {
        p.theme.blend(p.outline, p.on_primary, t)
    };
    let edge = if disabled {
        Color::Rgba(0)
    } else {
        p.theme.with_alpha(p.outline, 1. - t)
    };
    row().size(52., 40.).shrink(0.).show(ui, |ui| {
        box_()
            .absolute(0., 4.)
            .width(52.)
            .capsule(32.)
            .background(track)
            .border(2., edge)
            .show(ui);
        box_()
            .absolute(center - 20., 0.)
            .circle(40.)
            .background(halo)
            .show(ui);
        box_()
            .absolute(center - size / 2., 20. - size / 2.)
            .circle(size)
            .background(thumb)
            .show(ui);
    });
}

fn check_face(ui: &mut Ui<'_>, p: Palette, on: bool, disabled: bool) {
    let ink = if disabled {
        p.theme.with_alpha(p.on_surface, 0.38)
    } else if on {
        p.primary
    } else {
        p.on_surface_variant
    };
    let halo = p
        .theme
        .with_alpha(ink, crate::HALO.opacity(ui, disabled, Animation::SNAPPY));
    row().circle(40.).center().background(halo).show(ui, |ui| {
        let face = row().size(18., 18.).radius(2.).center();
        if on {
            face.background(ink).show(ui, |ui| {
                icon(&icons::CHECK)
                    .size(14., 14.)
                    .color(if disabled { p.surface } else { p.on_primary })
                    .show(ui);
            });
        } else {
            face.border(2., ink).show(ui, |_| {});
        }
    });
}

/// Reuse Tree's radio semantics, arrow keys, roving focus and disabled handling.
pub fn radio_group<'a>(
    label: &'a str,
    selected: &'a mut usize,
    labels: &'a [&'a str],
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        plico_tree::widgets::radio_group(selected, labels)
            .aria_label(label)
            .show_custom(
                ui,
                column(),
                |button, _| {
                    crate::ACTION_LAYER
                        .apply(button, &p.theme, Color::Rgba(0), p.on_surface)
                        .capsule(40.)
                        .gap(4.)
                        .justify(Justify::Start)
                },
                |ui, name, active| {
                    let ink = if active {
                        p.primary
                    } else {
                        p.on_surface_variant
                    };
                    row().size(40., 40.).center().show(ui, |ui| {
                        row().circle(20.).border(2., ink).center().show(ui, |ui| {
                            if active {
                                box_().circle(10.).background(ink).show(ui);
                            }
                        });
                    });
                    Type::BodyLarge
                        .text(name)
                        .color(p.on_surface)
                        .semantic_hidden()
                        .show(ui);
                },
            )
    })
}
