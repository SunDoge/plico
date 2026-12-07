//! Drag inside a bounded area to move the marker.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (0.0f64, 0.0f64),
        |(x, y), ui| {
            let (old_x, old_y) = (*x, *y);
            column().width(216.).height(126.).position(Position::Relative).radius(10.).background(Color::Panel)
                .show(ui, |ui| {
                    drag_area_content(
                        ui,
                        "Move marker",
                        |ui| {
                            column().width(216.).height(126.).position(Position::Relative).show(ui, |ui| {
                                box_().absolute((97. + old_x) as f32, (52. + old_y) as f32).width(22.).height(22.)
                                    .radius(11.).background(Color::Accent).show(ui);
                            });
                        },
                        &mut |dx, dy| {
                            *x = (old_x + dx).clamp(-78., 78.);
                            *y = (old_y + dy).clamp(-40., 40.);
                        },
                    );
                });
        },
    );
}
