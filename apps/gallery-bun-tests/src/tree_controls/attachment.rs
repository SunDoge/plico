use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{AttachmentPoint, Direction, Motion};
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

#[napi(object)]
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
    pub wrapping_text: Option<String>,
    pub nested: Option<bool>,
}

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
        let nested = c.nested.unwrap_or(false);
        let (target, panel) = if c.side {
            (AttachmentPoint::TopEnd, AttachmentPoint::TopStart)
        } else {
            (AttachmentPoint::Bottom, AttachmentPoint::Top)
        };
        ui.provide(direction, |ui| {
            column().size_full().show(ui, |ui| {
                column().absolute(c.x as f32, c.y as f32).size(60., 24.).translate(self.offset[0], self.offset[1])
                    .show(ui, |ui| {
                        let mut popup = anchored_popover("Attached panel", &mut self.popup)
                            .trigger(button("Open").size_full()).attachment(target, panel).edge_margin(c.edge as f32)
                            .gap(6.).width(120.).scale(c.scale as f32).motion(Motion::None);
                        if c.wrapping_text.is_none() {
                            popup = popup.height(80.);
                        }
                        if c.attached_origin {
                            popup = popup.attached_origin();
                        }
                        if popup.show(ui, |ui| {
                            if let Some(message) = &c.wrapping_text {
                                text(message).wrap(true).show(ui);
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

#[napi]
pub fn mount_attachment(config: AttachmentConfig) -> Result<TreeSession> {
    if config.width == 0 || config.height == 0 {
        return Err(Error::from_reason("attachment viewport must be positive"));
    }
    let size = Size::new(config.width as f32, config.height as f32);
    let view = AttachmentView {
        config,
        popup: false,
        companion: false,
        offset: [0.; 2],
        other_offset: 0.,
    };
    Ok(TreeSession::mount(TreeTester::with_viewport(
        Controls::Attachment(view),
        size,
    )))
}

impl TreeSession {
    fn update_attachment(&mut self, update: impl FnOnce(&mut AttachmentView)) -> Result<()> {
        let Controls::Attachment(view) = self.tester.view_mut() else {
            return Err(Error::from_reason("session does not contain an attachment"));
        };
        update(view);
        self.tester.source.request_rebuild();
        self.tester.frame();
        Ok(())
    }
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn open_companion(&mut self) -> Result<()> {
        self.update_attachment(|view| view.companion = true)
    }

    #[napi]
    pub fn translate_other_anchor(&mut self, x: f64) -> Result<()> {
        self.update_attachment(|view| view.other_offset = x as f32)
    }

    #[napi]
    pub fn translate_attachment_anchor(&mut self, x: f64, y: f64) -> Result<()> {
        self.update_attachment(|view| view.offset = [x as f32, y as f32])
    }

    #[napi]
    pub fn attachment_layout_runs(&self) -> f64 {
        self.tester.source.tree.overlay_layout_runs() as f64
    }
}
