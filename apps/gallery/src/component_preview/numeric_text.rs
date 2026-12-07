//! Roll the changed digits upwards or downwards as the counter changes.
//! @family Motion

use plico::drawing::BezPath;
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (0_i64, false, false, [false; 4]),
        |(counter, direction, checked, hovered), ui| {
            let previous = (*counter, *direction, *checked, *hovered);
            column().align(Align::Center).show(ui, |ui| {
                row().gap(16.).align(Align::Center).show(ui, |ui| {
                    if button("−").aria_label("Decrease").show(ui).clicked() {
                        *counter = counter.saturating_sub(1);
                        *direction = true;
                    }
                    column().width(80.).align(Align::Center).show(ui, |ui| {
                        numeric_text(&counter.to_string(), *direction).font_size(32.).weight(700).show(ui);
                    });
                    if button("+").aria_label("Increase").show(ui).clicked() {
                        *counter = counter.saturating_add(1);
                        *direction = false;
                    }
                    let drawn = ui.animate_to(if *checked { 1. } else { 0. }, Animation::SMOOTH);
                    let resp = checkbox_base("Task completed", *checked).width(36.).height(36.).radius(8.)
                        .border(2., Color::Border).show_children(ui, |ui| {
                            canvas(drawn, |&drawn, _frame, drawing| {
                                let mut path = BezPath::new();
                                path.move_to((7., 17.));
                                path.line_to((13., 23.));
                                path.line_to((25., 9.));
                                drawing.stroke_trimmed(&path, 0. ..f64::from(drawn), Color::Accent, 3.);
                                false
                            }).size(32., 32.).show(ui);
                        });
                    if resp.clicked() {
                        *checked = !*checked;
                    }
                });
                row().gap(10.).padding_top(10.).show(ui, |ui| {
                    for (id, color) in [0x2563eb, 0x16a34a, 0xd97706, 0xdb2777].into_iter().enumerate()
                    {
                        let amount =
                            ui.animate_to(if hovered[id] { 1. } else { 0. }, Animation::SNAPPY);
                        let scale = 1. + 0.06 * amount;
                        let resp = column().key(id).width(56.).height(40.).track_hover().show(ui, |ui| {
                            column().width_full().height_full().radius(8.).background(Color::Literal(color))
                                .translate(0., -6. * amount).scale(scale).show(ui, |_| {});
                        }).response;
                        hovered[id] = resp.hovered();
                    }
                });
            });
            if (*counter, *direction, *checked, *hovered) != previous {
                ui.request_rebuild();
            }
        },
    );
}
