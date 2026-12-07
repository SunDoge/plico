//! Scene-backed Liquid Glass controls composed on `plico-tree`.

use std::ops::RangeInclusive;

use plico::SvgAsset;

use crate::{
    Align, Color, Elevation, Justify, LiquidGlass, Position, Ui,
    widgets::{
        Flex, MenuItem, SelectOption, anchored_popover, box_, button as plain_button, button_base,
        checkbox, checkbox_base, column, glass_surface, icon, menu, row, select as plain_select,
        slider as plain_slider, switch, tabs as plain_tabs, text,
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
#[track_caller]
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
#[track_caller]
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
#[track_caller]
pub fn button(ui: &mut Ui<'_>, label: &str) -> bool {
    plain_button(label)
        .height(40.)
        .radius(20.)
        .material(LiquidGlass::regular())
        .show(ui)
        .clicked()
}

/// Large clear glass button with leading icon.
#[track_caller]
pub fn clear_button(ui: &mut Ui<'_>, label: &str, glyph: &SvgAsset) -> bool {
    clear_button_with_pulse(ui, label, glyph, None).clicked
}

/// Animate a scripted press without focusing or activating the button.
#[track_caller]
#[rustfmt::skip]
pub fn clear_button_with_pulse(
    ui: &mut Ui<'_>,
    label: &str,
    glyph: &SvgAsset,
    token: Option<u64>,
) -> ClearButtonResponse {
    row().height(64.).show(ui, |ui| {
        ui.local(ClearInteraction::default, |interaction, ui| {
            let now = ui.now();
            let reduced = ui.display_preferences().reduce_motion;
            if token != interaction.token {
                interaction.token = token;
                interaction.release = (token.is_some() && !reduced)
                    .then(|| now + std::time::Duration::from_millis(160));
            }
            let pulse_finished = interaction.release.is_some_and(|deadline| now >= deadline);
            if pulse_finished || reduced {
                interaction.release = None;
            }
            if let Some(deadline) = interaction.release {
                ui.request_rebuild_at(deadline);
            }
            let active = interaction.release.is_some();
            let hover = animate_optics(ui, !reduced && (interaction.hovered || active), 120);
            let press = animate_optics(ui, !reduced && (interaction.pressed || active), 150);
            let response = button_base(label).height(64.).radius(32.).padding_x(32.).align(Align::Center)
                .justify(Justify::Center).track_hover().track_press().show_children(ui, |ui| {
                    let _ = super::glass_surface::glass_control_surface(ui, LiquidGlass::clear(), 32., 0.,
                        [hover, press]);
                    row().gap(10.).align(Align::Center).scale(1. + hover * 0.04 + press * 0.04).show(ui, |ui| {
                        icon(glyph).size(20., 20.).show(ui);
                        text(label).font_size(18.).weight(600).semantic_hidden().show(ui);
                    });
                }).response;
            if (interaction.hovered, interaction.pressed)
                != (response.hovered(), response.pressed())
            {
                interaction.hovered = response.hovered();
                interaction.pressed = response.pressed();
                ui.request_rebuild();
            }
            ClearButtonResponse {
                clicked: response.clicked(),
                pulse_finished,
            }
        })
    }).inner
}

#[derive(Default)]
struct ClearInteraction {
    token: Option<u64>,
    release: Option<std::time::Duration>,
    hovered: bool,
    pressed: bool,
}

/// Grouped glass button container.
pub fn button_group(vertical: bool) -> Flex {
    let base = if vertical { column() } else { row() };
    base.radius(20.)
        .padding(4.)
        .gap(4.)
        .align(Align::Center)
        .material(LiquidGlass::regular())
}

/// Item inside a [`button_group`].
#[track_caller]
pub fn group_item(ui: &mut Ui<'_>, label: &str) -> bool {
    button_base(label)
        .padding_x(12.)
        .padding_y(6.)
        .radius(16.)
        .hover_background(Color::ControlHover)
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
#[track_caller]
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
#[track_caller]
pub fn badge(ui: &mut Ui<'_>, label: &str, min_width: f32) {
    badge_with_material(ui, label, min_width, LiquidGlass::regular());
}

/// Badge using a custom glass tint.
#[track_caller]
pub fn badge_with_material(ui: &mut Ui<'_>, label: &str, min_width: f32, material: LiquidGlass) {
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
}

/// Morphing glass action button with idle / working / success states.
#[track_caller]
pub fn action_button(ui: &mut Ui<'_>, label: &str, state: ActionState) -> bool {
    let display = match state {
        ActionState::Idle => label,
        ActionState::Pending => "Working…",
        ActionState::Success => "Done",
    };
    action_button_display(ui, label, display, state, state == ActionState::Pending)
}

/// Customize the current label of a glass action button.
#[track_caller]
pub fn action_button_with_label(ui: &mut Ui<'_>, label: &str, state: ActionState) -> bool {
    action_button_display(ui, label, label, state, state != ActionState::Idle)
}

#[track_caller]
fn action_button_display(
    ui: &mut Ui<'_>,
    label: &str,
    display: &str,
    state: ActionState,
    disabled: bool,
) -> bool {
    let success = state == ActionState::Success;
    let material = if success {
        LiquidGlass {
            tint: Color::Success,
            tint_opacity: 0.88,
            fallback: Color::Success,
            ..LiquidGlass::regular()
        }
    } else {
        LiquidGlass::regular()
    };
    let fg = if success {
        Color::OnAccent
    } else {
        Color::Foreground
    };
    button_base(label)
        .disabled(disabled)
        .height(44.)
        .padding_x(24.)
        .radius(22.)
        .material(material)
        .align(Align::Center)
        .justify(Justify::Center)
        .show_children(ui, |ui| {
            text(display)
                .font_size(15.)
                .weight(600)
                .color(fg)
                .semantic_hidden()
                .show(ui);
        })
        .clicked()
}

mod slide;
pub use slide::{slide_to_confirm, slide_to_confirm_xl};

/// Glass segmented tab bar.
#[track_caller]
pub fn tabs(ui: &mut Ui<'_>, selected: &mut usize, labels: &[&str], tab_width: f32) {
    let _ = plain_tabs(selected, labels).glass_pill(tab_width).show(ui);
}

/// Glass dropdown menu wrapping [`menu`].
#[track_caller]
pub fn dropdown_menu<'a>(
    ui: &mut Ui<'_>,
    label: &'a str,
    open: &'a mut bool,
    items: &'a [MenuItem<'a, &'a str>],
) -> Option<&'a str> {
    menu(label, open).show(ui, items)
}

/// Glass popover wrapping [`anchored_popover`].
#[track_caller]
pub fn popover(ui: &mut Ui<'_>, label: &str, open: &mut bool, content: impl FnOnce(&mut Ui<'_>)) {
    anchored_popover(label, open).show(ui, content);
}

/// Glass select wrapping [`select`].
#[track_caller]
pub fn select<T: Clone + PartialEq + 'static>(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut T,
    options: &[SelectOption<'_, T>],
    width: f32,
) -> bool {
    plain_select(label, value, options).width(width).show(ui)
}

/// Glass switch row with title and muted description.
#[track_caller]
pub fn glass_switch_with_description(
    ui: &mut Ui<'_>,
    title: &str,
    description: &str,
    checked: &mut bool,
) {
    row()
        .width_full()
        .padding_x(12.)
        .padding_y(8.)
        .radius(12.)
        .gap(12.)
        .align(Align::Center)
        .material(LiquidGlass::regular())
        .show(ui, |ui| {
            column().grow(1.).gap(2.).show(ui, |ui| {
                text(title).font_size(14.).weight(600).show(ui);
                text(description)
                    .font_size(12.)
                    .color(Color::Muted)
                    .show(ui);
            });
            switch(title, checked).indicator_only().show(ui);
        });
}

/// Glass checkbox.
#[track_caller]
pub fn glass_checkbox(ui: &mut Ui<'_>, label: &str, checked: &mut bool) {
    checkbox(label, checked).show(ui);
}

/// Circular glass checkbox.
#[track_caller]
pub fn glass_checkbox_circle(ui: &mut Ui<'_>, label: &str, checked: &mut bool) {
    let fill = if *checked {
        Color::Accent
    } else {
        Color::Control
    };
    let response = checkbox_base(label, *checked)
        .height(24.)
        .gap(7.)
        .align(Align::Center)
        .show_children(ui, |ui| {
            row()
                .size(17., 17.)
                .radius(8.5)
                .border(1., Color::Border)
                .background(fill)
                .align(Align::Center)
                .justify(Justify::Center)
                .show(ui, |ui| {
                    if *checked {
                        icon(&plico::icons::CHECK)
                            .size(12., 12.)
                            .color(Color::OnAccent)
                            .show(ui);
                    }
                });
            text(label).semantic_hidden().show(ui);
        });
    if response.clicked() {
        *checked = !*checked;
        ui.request_rebuild();
    }
}

/// Glass slider.
#[track_caller]
pub fn glass_slider(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    width: f32,
) {
    let width = width.max(32.);
    row().size(width, 28.).show(ui, |ui| {
        let (min, max) = (*range.start(), *range.end());
        let response = plain_slider(label, value, range)
            .step(step)
            .unstyled()
            .channel_inset(12.)
            .size(width, 28.)
            .show(ui);
        if response.changed() {
            ui.request_rebuild();
        }
        let fraction = if max > min {
            ((*value - min) / (max - min)).clamp(0., 1.) as f32
        } else {
            0.
        };
        let center = 12. + (width - 24.) * fraction;
        box_()
            .absolute(0., 11.)
            .size(width, 6.)
            .radius(3.)
            .background(Color::ControlPressed)
            .show(ui);
        box_()
            .absolute(0., 11.)
            .size(center, 6.)
            .radius(3.)
            .background(Color::Accent)
            .show(ui);
        let press = animate_optics(ui, response.pressed(), 130);
        let diameter = 22. + press * 4.;
        row()
            .absolute(-diameter * 0.5, (28. - diameter) * 0.5)
            .size(diameter, diameter)
            .radius(diameter * 0.5)
            .translate(center, 0.)
            .material(LiquidGlass::regular())
            .show(ui, |_| {});
    });
}

/// A scene-backed button with separately animated hover and press optics.
#[track_caller]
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

#[track_caller]
fn animate_optics(ui: &mut Ui<'_>, active: bool, ms: u64) -> f32 {
    ui.animate_to(
        f32::from(active),
        plico::Animation::tween(std::time::Duration::from_millis(ms), plico::Easing::EaseOut),
    )
}

/// A clipped ribbon of text refracted through a glass badge.
/// The speed is in loops per second. Zero holds a static label.
#[track_caller]
#[rustfmt::skip]
pub fn badge_with_speed(ui: &mut Ui<'_>, label: &str, width: f32, speed: f32) {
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
}
