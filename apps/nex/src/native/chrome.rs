//! Nex's layered edges and timing from src/ui/tokens.ts at ed71107.
//! Keep decoration out of flex layout and input handling.
use super::*;
use plico::{Animation, BoxShadow, Easing, SvgAsset};
use plico_tree::widgets::inset_shadow;
use std::time::Duration;

pub(super) fn ease() -> Easing {
    Easing::cubic_bezier(0.2, 0.8, 0.2, 1.)
}

pub(super) fn wash() -> Animation {
    Animation::tween(Duration::from_millis(120), ease())
}

pub(super) fn glass(panel: bool) -> LiquidGlass {
    LiquidGlass {
        interactive: !panel,
        saturation: if panel { 1.7 } else { 1.6 },
        frost: if panel { 0.85 } else { 0.45 },
        tint_opacity: if panel { 0.5 } else { 0. },
        bevel: if panel { 16. } else { 6. },
        ..LiquidGlass::regular()
    }
}

#[derive(Clone, Copy)]
pub(super) enum IconStyle {
    Plain,
    Pane(bool),
    Toolbar(bool),
}

#[component]
pub(super) fn icon_button(
    ui: &mut Ui,
    icon: &'static SvgAsset,
    label: &str,
    style: IconStyle,
) -> bool {
    let (size, radius, glyph) = match style {
        IconStyle::Plain => (24., 12., 14.),
        IconStyle::Pane(_) => (24., 6., 14.),
        IconStyle::Toolbar(_) => (32., 16., 16.),
    };
    let disabled = matches!(style, IconStyle::Pane(false));
    let mut button = button_base(label)
        .key(label)
        .size(size, size)
        .shrink(0.)
        .padding(0.)
        .radius(radius)
        .disabled(disabled)
        .background(Color::Rgba(0))
        .track_hover()
        .track_press()
        .align(Align::Center)
        .justify(Justify::Center);
    if !disabled {
        button = button.tooltip(label);
    }
    if matches!(style, IconStyle::Toolbar(true)) {
        button = button.material(glass(false));
    }
    button
        .show_children(ui, |ui| {
            let hover = ui.animate_to(f32::from(ui.current_hovered()), wash());
            let press = ui.animate_to(f32::from(ui.current_pressed()), wash());
            let ink = if ui.theme().is_dark() {
                Color::Literal(0xffffff)
            } else {
                Color::Literal(0)
            };
            let alpha = 0.08 * hover + 0.10 * press;
            if alpha > 0. {
                box_()
                    .absolute(0., 0.)
                    .size_full()
                    .radius(radius)
                    .background(ink.with_alpha(alpha))
                    .show(ui);
            }
            svg(icon)
                .size(glyph, glyph)
                .color(ui.theme().with_alpha(
                    Color::Foreground,
                    if disabled { 0.32 } else { 0.72 + 0.28 * hover },
                ))
                .show(ui);
        })
        .response
        .clicked()
}

pub(super) fn tool(ui: &mut Ui, icon: &'static SvgAsset, label: &str) -> bool {
    icon_button(ui, icon, label, IconStyle::Plain)
}

#[component]
fn rim(ui: &mut Ui, radius: f32, layers: &[(f32, f32, f32, f32)], strength: f32) {
    if strength <= 0. {
        return;
    }
    for (i, &(y, blur, spread, opacity)) in layers.iter().enumerate() {
        ui.keyed(i, |ui| {
            inset_shadow(BoxShadow {
                offset_x: 0.,
                offset_y: y,
                blur,
                spread,
                color: Color::Literal(0xffffff),
                opacity: opacity * strength,
            })
            .absolute(0., 0.)
            .size_full()
            .radius(radius)
            .show(ui);
        });
    }
}

#[component]
pub(super) fn tab_face(ui: &mut Ui, selected: bool, hovered: bool) {
    let dark = ui.theme().is_dark();
    let active = ui.animate_to(f32::from(selected), wash());
    let hover = ui.animate_to(f32::from(hovered && !selected), wash());
    let (fill, line, sheen, edge) = if dark {
        (0.11, 0.24, 0.10, 0.45)
    } else {
        (0.42, 0.75, 0.4, 0.16)
    };
    if active > 0. || hover > 0. {
        let base = if dark || active > 0. {
            Color::Literal(0xffffff)
        } else {
            Color::Literal(0)
        };
        box_()
            .absolute(0., 0.)
            .size_full()
            .radius(17.)
            .background(base.with_alpha(fill * active + 0.06 * hover))
            .border(0.5, Color::Literal(0).with_alpha(edge * active))
            .show(ui);
    }
    rim(
        ui,
        17.,
        &[
            (1., 0., 0., line),
            (-1., 0., 0., line),
            (6., 5., -5., sheen),
            (-6., 5., -5., sheen),
        ],
        active,
    );
}

pub(super) fn pane_edge(ui: &mut Ui) {
    if ui.theme().is_dark() {
        rim(
            ui,
            8.,
            &[
                (1., 0., 0., 0.10),
                (-1., 0., 0., 0.14),
                (0., 0., 1., 0.04),
                (8., 8., -8., 0.09),
                (-8., 8., -8., 0.12),
            ],
            1.,
        );
    } else {
        rim(ui, 8., &[(1., 0., 0., 0.45), (-1., 0., 0., 0.45)], 1.);
    }
}
