//! Drag a cloth surface to deform its content.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    const STAGE: [f32; 2] = [230., 180.];
    const CARD: [f32; 2] = [160., 130.];
    let now = ui.now();
    let reduce_motion = ui.reduced_motion();
    ui.local(ClothMotion::default, |motion, ui| {
        let mut pointer = None;
        let resp = button_base("Drag cloth").size(STAGE[0], STAGE[1])
            .position(Position::Relative).show_children(ui, |ui| {
                let surface = ClothSurface::new(STAGE, CARD, Color::Surface).radius(14.);
                let _ = cloth_surface(ui, surface, motion, |ui| {
                    column().size(CARD[0], CARD[1]).background(Color::Accent).center()
                        .child(text("Drag the cloth").color(Color::OnAccent)).show(ui);
                });
            }).response;
        if resp.pressed() {
            pointer = Some([0., 0.]);
        }
        if reduce_motion {
            *motion = ClothMotion::default();
        } else {
            motion.advance(now, pointer, CARD);
            ui.request_animation_frame_if(motion.is_active());
        }
    });
}
