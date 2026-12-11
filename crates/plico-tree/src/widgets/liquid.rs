//! Scene-backed Liquid Glass controls composed on `plico-tree`.

use plico::{Animation, SpringOptions};
use std::time::Duration;

use crate::{
    Align, Color, Component, Elevation, Justify, LiquidGlass, Position, Ui, component_view,
    widgets::{
        Flex, MenuItem, SelectOption, anchored_popover, box_, button as plain_button, button_base,
        column, glass_surface, menu, row, select as plain_select, tabs as plain_tabs, text,
    },
};

pub use plico::widgets::liquid::{ActionState, ClearButtonResponse};

/// Glass card container.
pub fn card() -> Flex {
    column()
        .padding(20.)
        .gap(12.)
        .radius(24.)
        .material(LiquidGlass::regular())
}

/// Clear frosted card sampling the scene behind it.
pub fn frosted_card<R>(
    ui: &mut Ui<'_>,
    width: f32,
    height: f32,
    padding: f32,
    contents: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    column()
        .width(width)
        .height(height)
        .position(Position::Relative)
        .radius(28.)
        .corner_smoothing(0.)
        .elevation(Elevation::FLOATING)
        .show(ui, |ui| {
            let _ = glass_surface(ui, LiquidGlass::regular(), 28., 0.);
            column()
                .size_full()
                .padding(padding)
                .justify(Justify::SpaceBetween)
                .show(ui, contents)
                .inner
        })
        .inner
}

/// Positioned glass lens surface.
pub fn lens(ui: &mut Ui<'_>, x: f32, y: f32, width: f32, height: f32) {
    let radius = (width.min(height) * 0.5).max(0.);
    box_()
        .absolute(x, y)
        .size(width, height)
        .radius(radius)
        .corner_smoothing(0.)
        .material(LiquidGlass::clear())
        .show(ui);
}

/// Standard pill glass button.
pub fn button(ui: &mut Ui<'_>, label: &str) -> bool {
    plain_button(label)
        .height(40.)
        .radius(20.)
        .material(LiquidGlass::regular())
        .show(ui)
        .clicked()
}

mod clear;
pub use clear::{clear_button, clear_button_with_pulse};

mod group;
pub use group::{ButtonGroup, button_group};

/// Item inside a [`button_group`].
pub fn group_item(ui: &mut Ui<'_>, label: &str) -> bool {
    button_base(label)
        .padding_x(12.)
        .padding_y(6.)
        .radius(16.)
        .show_children(ui, |ui| {
            text(label)
                .font_size(14.)
                .weight(500)
                .semantic_hidden()
                .show(ui);
        })
        .clicked()
}

/// Hairline separator inside a [`button_group`].
pub fn group_separator(ui: &mut Ui<'_>, vertical: bool) {
    if vertical {
        box_()
            .width_full()
            .height(1.)
            .background(Color::Border)
            .show(ui);
    } else {
        box_()
            .width(1.)
            .height(18.)
            .background(Color::Border)
            .show(ui);
    }
}

/// Rounded glass status badge.
pub fn badge(label: &str, min_width: f32) -> impl Component<Response = ()> + '_ {
    badge_with_material(label, min_width, LiquidGlass::regular())
}

/// Badge using a custom glass tint.
pub fn badge_with_material(
    label: &str,
    min_width: f32,
    material: LiquidGlass,
) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        row()
            .min_width(min_width)
            .height(28.)
            .padding_x(12.)
            .radius(14.)
            .align(Align::Center)
            .justify(Justify::Center)
            .material(material)
            .show(ui, |ui| {
                text(label).font_size(13.).weight(600).show(ui);
            });
    })
}

mod action;
pub use action::{action_button, action_button_with_label};

pub(super) const fn spring(omega: f64, damping: f64) -> Animation {
    Animation {
        spring: SpringOptions {
            duration: Duration::ZERO,
            mass: 1.,
            stiffness: omega * omega,
            damping: 2. * omega * damping,
            precision: 0.0005,
            ..Animation::SMOOTH.spring
        },
        ..Animation::SMOOTH
    }
}

const PRESS_SPRING: Animation = spring(16., 0.6);

fn control_lens(ui: &mut Ui<'_>, glass: LiquidGlass, radius: f32, bend: f32) {
    super::glass_surface::paint_glass(ui, glass, radius, 0., |ui, glass| {
        glass.control_lens_shader_surface(ui.theme(), radius, bend)
    })
    .expect("valid glass control lens shader");
}

mod slide;
pub use slide::{slide_to_confirm, slide_to_confirm_xl};

/// Glass segmented tab bar.
pub fn tabs(ui: &mut Ui<'_>, selected: &mut usize, labels: &[&str], tab_width: f32) {
    let _ = plain_tabs(selected, labels).glass_pill(tab_width).show(ui);
}

/// Glass dropdown menu wrapping [`menu`].
pub fn dropdown_menu<'a>(
    ui: &mut Ui<'_>,
    label: &'a str,
    open: &'a mut bool,
    items: &'a [MenuItem<'a, &'a str>],
) -> Option<&'a str> {
    menu(label, open).glass().show(ui, items)
}

/// Glass popover wrapping [`anchored_popover`].
pub fn popover(ui: &mut Ui<'_>, label: &str, open: &mut bool, content: impl FnOnce(&mut Ui<'_>)) {
    anchored_popover(label, open)
        .material(LiquidGlass::regular())
        .show(ui, content);
}

/// Glass select wrapping [`select`].
pub fn select<T: Clone + PartialEq + 'static>(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut T,
    options: &[SelectOption<'_, T>],
    width: f32,
) -> bool {
    plain_select(label, value, options)
        .width(width)
        .glass()
        .show(ui)
}

mod toggle;
pub use toggle::{
    glass_checkbox, glass_checkbox_circle, glass_switch, glass_switch_with_description,
};

mod slider;
pub use slider::glass_slider;

/// A scene-backed button with separately animated hover and press optics.
#[rustfmt::skip]
pub fn material_button(
    ui: &mut Ui<'_>,
    label: &str,
    material: LiquidGlass,
    primary: bool,
    enabled: bool,
    elevation: Option<Elevation>,
) -> bool {
    ui.local(
        || [false; 2],
        |interaction, ui| {
            let hover = animate_optics(ui, interaction[0], 120);
            let press = animate_optics(ui, interaction[1], 150);
            let mut control = button_base(label).height(40.).padding_x(12.).radius(20.).position(Position::Relative)
                .align(Align::Center).justify(Justify::Center).track_hover().track_press().disabled(!enabled);
            if let Some(elevation) = elevation {
                control = control.elevation(elevation);
            }
            let response = control.show_children(ui, |ui| {
                let mut material = material;
                if primary {
                    material.tint = Color::Accent;
                    material.tint_opacity = material.tint_opacity.max(0.24);
                    material.fallback = Color::Accent;
                }
                super::glass_surface::glass_control_surface(
                    ui,
                    material,
                    20.,
                    1.,
                    [hover, press],
                ).expect("valid glass button shader");
                let color = if !enabled {
                    Color::Muted
                } else if primary && ui.display_preferences().reduce_transparency {
                    Color::OnAccent
                } else {
                    Color::Foreground
                };
                text(label).color(color).weight(600).semantic_hidden().show(ui);
            }).response;
            let next = [enabled && response.hovered(), enabled && response.pressed()];
            if *interaction != next {
                *interaction = next;
                ui.request_rebuild();
            }
            response.clicked()
        },
    )
}

fn animate_optics(ui: &mut Ui<'_>, active: bool, ms: u64) -> f32 {
    ui.animate_to(
        f32::from(active),
        plico::Animation::tween(std::time::Duration::from_millis(ms), plico::Easing::EaseOut),
    )
}

/// A clipped ribbon of text refracted through a glass badge.
/// The speed is in loops per second. Zero holds a static label.
#[rustfmt::skip]
pub fn badge_with_speed(label: &str, width: f32, speed: f32) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        ui.local(
            || (None, 0_f64),
            |(previous, phase), ui| {
                let preferences = ui.display_preferences();
                let active = speed.is_finite()
                    && speed > 0.
                    && !preferences.reduce_motion
                    && !preferences.reduce_transparency;
                let width = width.max(24.);
                let now = ui.now();
                if active {
                    if let Some(before) = previous.replace(now) {
                        *phase = (*phase + now.saturating_sub(before).as_secs_f64() * f64::from(speed)).fract();
                    }
                    ui.request_animation_frame();
                } else {
                    *previous = None;
                }
                row().size(width, 26.).radius(13.).clip(true).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                    if active {
                        let advance = width;
                        row().absolute(0., 0.).height_full().translate(-(*phase as f32) * advance, 0.).show(ui, |ui| {
                            for index in 0..2 {
                                row().key(index).size(advance, 26.).shrink(0.).gap(4.).align(Align::Center)
                                    .show(ui, |ui| {
                                        box_().size(4., 4.).background(Color::Foreground).show(ui);
                                        text(label).font_size(12.).weight(600).semantic_hidden().show(ui);
                                    });
                            }
                        });
                    } else {
                        text(label).font_size(12.).weight(600).show(ui);
                    }
                    if !preferences.reduce_transparency {
                        glass_surface(
                            ui,
                            LiquidGlass {
                                bevel: 5.,
                                refraction: 0.42,
                                rim: 0.7,
                                ..LiquidGlass::lens()
                            },
                            13.,
                            1.,
                        ).expect("valid glass badge shader");
                    }
                });
            },
        );
    })
}
