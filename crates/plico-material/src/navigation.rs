use crate::{Palette, Type};
use plico::{Animation, SvgAsset};
use plico_tree::prelude::*;

/// Height reserved by the bottom navigation bar.
pub const NAVIGATION_HEIGHT: f32 = 80.;

/// Vertical Material destinations. Each label must be unique within the bar.
/// Uses Tree tabs for selection semantics, focus traversal and arrow keys.
pub fn navigation_bar<'a>(
    selected: &'a mut usize,
    destinations: &'a [(&'a str, &'a SvgAsset)],
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        let labels: Vec<_> = destinations.iter().map(|item| item.0).collect();
        plico_tree::widgets::tabs(selected, &labels)
            .fill_equally()
            .show_custom(
                ui,
                row()
                    .height(NAVIGATION_HEIGHT)
                    .shrink(0.)
                    .padding(8.)
                    .gap(4.)
                    .background(p.surface_container),
                |item, _| item.height(64.).radius(20.).track_press().track_hover(),
                |ui, label, active| {
                    let ink = if active {
                        p.on_secondary_container
                    } else {
                        p.on_surface_variant
                    };
                    let progress = ui
                        .animate_to_keyed("indicator", f32::from(active), Animation::SNAPPY)
                        .clamp(0., 1.);
                    let feedback = crate::ACTION_LAYER.opacity(ui, false, Animation::SNAPPY);
                    let indicator =
                        p.theme
                            .blend(p.surface_container, p.secondary_container, progress);
                    column().align(Align::Center).gap(4.).show(ui, |ui| {
                        row()
                            .width(64.)
                            .capsule(32.)
                            .center()
                            .background(p.theme.blend(indicator, ink, feedback))
                            .show(ui, |ui| {
                                if let Some((_, asset)) =
                                    destinations.iter().find(|item| item.0 == label)
                                {
                                    icon(asset).size(22., 22.).color(ink).show(ui);
                                }
                            });
                        Type::LabelMedium.control_label(label, ink).show(ui);
                    });
                },
            )
    })
}

/// Small top app bar with optional leading and trailing content.
pub fn app_bar<'a>(
    title: &'a str,
    leading: impl FnOnce(&mut Ui) + 'a,
    trailing: impl FnOnce(&mut Ui) + 'a,
) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        row()
            .width_full()
            .height(64.)
            .shrink(0.)
            .padding_x(12.)
            .gap(8.)
            .align(Align::Center)
            .background(p.surface)
            .show(ui, |ui| {
                leading(ui);
                Type::TitleLarge
                    .text(title)
                    .grow(1.)
                    .ellipsis(true)
                    .color(p.on_surface)
                    .show(ui);
                trailing(ui);
            });
    })
}

/// Equal-width primary tabs with roving keyboard focus.
pub fn tabs<'a>(
    selected: &'a mut usize,
    labels: &'a [&'a str],
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        plico_tree::widgets::tabs(selected, labels)
            .with_underline()
            .fill_equally()
            .show_custom(
                ui,
                row().height(48.).shrink(0.).background(p.surface),
                |item, _| item.height(48.).track_hover().track_press(),
                |ui, label, active| {
                    crate::ripple(ui);
                    let fg = if active {
                        p.primary
                    } else {
                        p.on_surface_variant
                    };
                    Type::TitleSmall
                        .control_label(label, fg)
                        .ellipsis(true)
                        .show(ui);
                },
            )
    })
}

/// A selectable list card. The caller owns the key and the trailing content.
pub fn list_item<'a>(
    label: &'a str,
    asset: &'a SvgAsset,
    supporting: Option<&'a str>,
    selected: bool,
    trailing: impl FnOnce(&mut Ui, Color) + 'a,
) -> impl Component<Response = Response> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        let (fill, ink) = p.container_colors(selected);
        button_base(label)
            .selected(selected)
            .width_full()
            .align(Align::Center)
            .height(92.)
            .padding_x(20.)
            .gap(16.)
            .radius(24.)
            .background(fill)
            .pressed_background(p.surface_highest)
            .show_children(ui, |ui| {
                icon(asset).size(32., 32.).color(ink).show(ui);
                column().min_width(0.).gap(4.).show(ui, |ui| {
                    Type::TitleMedium
                        .text(label)
                        .ellipsis(true)
                        .color(ink)
                        .show(ui);
                    if let Some(detail) = supporting {
                        Type::BodyMedium
                            .text(detail)
                            .ellipsis(true)
                            .color(ink)
                            .show(ui);
                    }
                });
                spacer().show(ui);
                trailing(ui, ink);
            })
            .response
    })
}

/// Navigation rows share the same destinations as the bottom bar.
pub fn drawer_items<'a>(
    selected: &'a mut usize,
    destinations: &'a [(&'a str, &'a SvgAsset)],
) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        let p = Palette::of(ui);
        for (i, &(name, asset)) in destinations.iter().enumerate() {
            let active = i == *selected;
            let fill = if active {
                p.secondary_container
            } else {
                Color::Rgba(0)
            };
            let item = button_base(name)
                .key(name)
                .selected(active)
                .width_full()
                .capsule(56.)
                .align(Align::Center)
                .gap(12.)
                .padding_x(16.)
                .background(fill);
            let response = crate::actions::action_content(
                ui,
                item,
                p.on_surface,
                Some((plico_tree::widgets::BoundIcon::new(asset), 24.)),
                Some((name, Type::LabelLarge)),
            );
            if response.on_click(ui, || *selected = i) {
                crate::close_panel(ui);
            }
        }
    })
}
