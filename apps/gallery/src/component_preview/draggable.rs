//! Throw a card between two resting positions with a selectable spring.
//! @family Motion
//! MyGO examples/gallery/main.go, “Flings that land” (MIT, 2b2ff53d).

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (0usize, [0.0f32, 0.0f32], SpringDragState::default()),
        |(preset, target, motion), ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                segmented(preset, &["Smooth", "Snappy", "Bouncy"]).aria_label("Spring").show(ui);
                let width = 322.0f32;
                let travel = (width - 122.).clamp(0., 200.);
                let anim = [Animation::SMOOTH, Animation::SNAPPY, Animation::BOUNCY][*preset];
                let lift =
                    ui.animate_to(if motion.dragging() { 1.06 } else { 1. }, Animation::SNAPPY);
                let snap = |p: [f32; 2]| [nearest_snap(&[0., travel])(p[0]), 0.];
                column().width_full().max_width(width).width(width).height(110.).position(Position::Relative)
                    .radius(10.).border(1., Color::Border).clip(true).show(ui, |ui| {
                        draggable_box("Fling card").horizontal_only().animation(anim).limits([0., travel], [0., 0.])
                            .bounds(DragBounds::Elastic(width), DragBounds::Rigid).scale(lift).absolute(16., 24.)
                            .width(90.).height(60.).radius(10.).background(Color::Accent).align(Align::Center)
                            .justify(Justify::Center).show(ui, motion, target, Some(&snap), |ui| {
                            text("Throw me").font_size(12.).weight(700).color(Color::OnAccent).show(ui);
                        });
                    });
            });
        },
    );
}
