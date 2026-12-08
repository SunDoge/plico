//! Drag freely or snap to one of three locations in two dimensions.
//! @family Motion

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || ([0.0f32; 2], true, SpringDragState::default()),
        |(offset, snapping, motion), ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                checkbox("Snap to points", &mut *snapping).show(ui);
                let width = 320.0f32;
                let x = (width - 72.).max(0.);
                let y = 108.0f32;
                let points = [[0., 0.], [x, 0.], [x * 0.5, y]];
                let snap = nearest_snap_point(&points);
                column().width(width).height(180.).position(Position::Relative).radius(10.).border(1., Color::Border)
                    .clip(true).show(ui, |ui| {
                        if *snapping {
                            for (index, [px, py]) in points.into_iter().enumerate() {
                                box_().key(index).absolute(32. + px, 32. + py).width(8.).height(8.).radius(4.)
                                    .background(Color::Muted).show(ui);
                            }
                        }
                        draggable_box("Free drag handle").animation(Animation::SMOOTH).limits([0., x], [0., y])
                            .bounds(DragBounds::Elastic(width), DragBounds::Elastic(180.)).absolute(12., 12.).width(48.)
                            .height(48.).radius(12.).background(Color::Accent).show(ui, motion, offset,
                                (*snapping).then_some(&snap as &dyn Fn([f32; 2]) -> [f32; 2]), |_| {});
                    });
            });
        },
    );
}
