use plico_tree::prelude::*;

use super::{CARD, PHOTOS, STAGE};

#[derive(Default)]
pub(crate) struct RetainedCloth {
    index: usize,
    motion: ClothMotion,
    anchor: Option<plico_tree::NodeId>,
}

impl RetainedCloth {
    #[rustfmt::skip]
    pub(crate) fn show(&mut self, ui: &mut Ui<'_>, stage: Color) {
        let pointer = self.anchor.and_then(|id| ui.rect_of(id)).zip(ui.pointer_position()).map(|(rect, pointer)| {
            let offset = pointer - rect.center();
            [offset.x as f32, offset.y as f32]
        });
        let (id, _) = button_base("Drag the cloth photo").size(STAGE[0], STAGE[1]).track_press()
            .show_children_id(ui, |ui| {
            if ui.display_preferences().reduce_motion {
                self.motion = ClothMotion::default();
            } else {
                self.motion.advance(ui.now(), if ui.current_pressed() { pointer } else { None }, CARD);
                if self.motion.is_active() {
                    ui.request_animation_frame();
                }
            }
            let (photo, aspect) = &PHOTOS[self.index];
            let height = CARD[1].max(CARD[0] / aspect);
            let width = height * aspect;
            let surface = ClothSurface::new(STAGE, CARD, stage).radius(21.);
            let _ = cloth_surface(ui, surface, &self.motion, |ui| {
                column().absolute((CARD[0] - width) * 0.5, (CARD[1] - height) * 0.5).size(width, height)
                    .show(ui, |ui| {
                        image(photo).size(width, height).show(ui);
                    });
            });
        });
        self.anchor = Some(id);
        row().gap(8.).align(Align::Center).show(ui, |ui| {
            let previous = button("Previous").show(ui).clicked();
            text_fmt(format_args!("{} / 3", self.index + 1)).color(Color::Muted).show(ui);
            let next = button("Next").show(ui).clicked();
            if previous || next {
                self.index = (self.index + if previous { 2 } else { 1 }) % 3;
                self.motion = ClothMotion::default();
                ui.request_rebuild();
            }
        });
    }
}
