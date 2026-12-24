use plico::{AttachmentPoint, Direction, Motion};
use plico_tree::{Size, prelude::*};

use super::{Fixture, UI, mount};

#[derive(Debug, tyle::Tyle)]
pub struct AttachmentConfig {
    pub width: u32,
    pub height: u32,
    pub x: f64,
    pub y: f64,
    pub edge: f64,
    pub side: bool,
    pub rtl: bool,
    pub scale: f64,
    pub attached_origin: bool,
    pub wrapping_text: String,
    pub nested: bool,
}

#[derive(Debug)]
pub(super) struct AttachmentView {
    config: AttachmentConfig,
    popup: bool,
    companion: bool,
    offset: [f32; 2],
    other_offset: f32,
}

impl AttachmentView {
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        let c = &self.config;
        let direction = if c.rtl { Direction::Rtl } else { Direction::Ltr };
        let nested = c.nested;
        let (target, panel) = if c.side {
            (AttachmentPoint::TopEnd, AttachmentPoint::TopStart)
        } else {
            (AttachmentPoint::Bottom, AttachmentPoint::Top)
        };
        ui.provide(direction, |ui| {
            column().size_full().show(ui, |ui| {
                column().absolute(c.x as f32, c.y as f32).size(60., 24.)
                    .translate(self.offset[0], self.offset[1]).show(ui, |ui| {
                        let mut popup = anchored_popover("Attached panel", &mut self.popup)
                            .trigger(button("Open").size_full()).attachment(target, panel).edge_margin(c.edge as f32)
                            .gap(6.).width(120.).scale(c.scale as f32).motion(Motion::None);
                        if c.wrapping_text.is_empty() {
                            popup = popup.height(80.);
                        }
                        if c.attached_origin {
                            popup = popup.attached_origin();
                        }
                        if popup.show(ui, |ui| {
                            if !c.wrapping_text.is_empty() {
                                text(&c.wrapping_text).wrap(true).show(ui);
                            }
                            if nested {
                                let (anchor, _) = button("Inside").height(20.).show_id(ui);
                                popover_at("Companion", anchor, &mut self.companion)
                                    .attachment(AttachmentPoint::TopEnd, AttachmentPoint::TopStart).gap(4.).width(80.)
                                    .height(48.).motion(Motion::None).show(ui, |ui| {
                                        button("Inspect").show(ui);
                                    });
                            }
                            button("Apply").show(ui).clicked()
                        }) == Some(true)
                        {
                            self.popup = false;
                            self.companion = false;
                            ui.request_rebuild();
                        }
                    });
                column().absolute(0., 0.).translate(self.other_offset, 0.).show(ui, |ui| {
                    let (other, _) = button("Other").show_id(ui);
                    if !nested {
                        popover_at("Companion", other, &mut self.companion).gap(0.).width(80.).height(48.)
                            .motion(Motion::None).show(ui, |ui| {
                                text("Second panel").show(ui);
                            });
                    }
                });
            });
        });
    }
}

#[tyle::export]
pub fn mount_attachment(config: AttachmentConfig) {
    assert!(config.width > 0 && config.height > 0);
    let size = Size::new(config.width as f32, config.height as f32);
    let view = AttachmentView {
        config,
        popup: false,
        companion: false,
        offset: [0.; 2],
        other_offset: 0.,
    };
    mount(Fixture::Attachment(view), size)
}

fn update_attachment(edit: impl FnOnce(&mut AttachmentView)) {
    super::update(|fixture| {
        let Fixture::Attachment(view) = fixture else {
            panic!("mount attachment first")
        };
        edit(view);
    });
}
#[tyle::export]
pub fn open_companion() {
    update_attachment(|view| view.companion = true);
}
#[tyle::export]
pub fn translate_other_anchor(x: f64) {
    update_attachment(|view| view.other_offset = x as f32);
}
#[tyle::export]
pub fn translate_attachment_anchor(x: f64, y: f64) {
    update_attachment(|view| view.offset = [x as f32, y as f32]);
}
#[tyle::export]
pub fn attachment_layout_runs() -> i64 {
    UI.with_borrow(|ui| ui.as_ref().unwrap().source.tree.overlay_layout_runs() as i64)
}
