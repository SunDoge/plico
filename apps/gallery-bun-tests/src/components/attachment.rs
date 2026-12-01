use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::{Style, prelude::*};
use plico_runtime::HostView;

use crate::session::Session;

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

struct AttachmentView {
    config: AttachmentConfig,
    popup: PopoverState,
    companion: PopoverState,
    offset: [f32; 2],
    other_offset: f32,
}

impl HostView for AttachmentView {
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let c = &self.config;
        let rtl = if c.rtl { Direction::Rtl } else { Direction::Ltr };
        let _ = column(cx).width_percent(100.).height_percent(100.).direction(rtl) + |cx| {
            let anchor = cx.popover_anchor("attachment");
            if button_base(cx, "Open").popover_anchor(anchor).absolute(c.x as f32, c.y as f32).width(60.)
                .height(24.).translate(self.offset[0], self.offset[1]).children(|cx| {
                text(cx, "Open");
            }).response.clicked()
            {
                self.popup.open();
                cx.request_rebuild();
            }
            let other = cx.popover_anchor("other");
            button_base(cx, "Other").popover_anchor(other).absolute(0., 0.).translate(self.other_offset, 0.)
                .children(|cx| { text(cx, "Other"); });
            if !c.nested.unwrap_or(false) {
            popover_base(cx, other, &mut self.companion).title("Companion")
                .attach_to(AttachmentPoint::Bottom, AttachmentPoint::Top).panel_style(Style {
                    width: Some(80.), height: Some(48.), ..Default::default()
                }).children(|cx| { text(cx, "Second panel"); });
            }
            let (target, panel) = if c.side {
                (AttachmentPoint::TopEnd, AttachmentPoint::TopStart)
            } else {
                (AttachmentPoint::Bottom, AttachmentPoint::Top)
            };
            let overlay = popover_base(cx, anchor, &mut self.popup).title("Attached panel").attach_to(target, panel)
                .attach_edge_margin(c.edge as f32).anchor_gap(6.).panel_style(Style {
                width: Some(120.),
                height: c.wrapping_text.is_none().then_some(80.),
                background: Some(Color::Panel),
                scale: [c.scale as f32; 2],
                ..Default::default()
            });
            let overlay = if c.attached_origin { overlay.attached_origin() } else { overlay };
            let _ = overlay + |cx| {
                if let Some(message) = &c.wrapping_text {
                    text(cx, message);
                }
                if c.nested.unwrap_or(false) {
                    let inner = cx.popover_anchor("inside");
                    button_base(cx, "Inside").popover_anchor(inner).height(20.).children(|cx| { text(cx, "Inside"); });
                    popover_base(cx, inner, &mut self.companion).title("Companion")
                        .attach_to(AttachmentPoint::TopEnd, AttachmentPoint::TopStart).anchor_gap(4.)
                        .panel_style(Style { width: Some(80.), height: Some(48.), ..Default::default() })
                        .children(|cx| { button(cx).text("Inspect"); });
                }
                if button(cx).text("Apply").clicked() {
                    cx.close_popover();
                }
            };
        };
    }
}

#[napi]
pub fn mount_attachment(config: AttachmentConfig) -> Result<Session> {
    let (width, height) = (config.width, config.height);
    Session::mount_component(
        AttachmentView {
            config,
            popup: PopoverState::default(),
            companion: PopoverState::default(),
            offset: [0.; 2],
            other_offset: 0.,
        },
        width,
        height,
    )
}

#[napi]
impl Session {
    #[napi]
    pub fn open_companion(&mut self) -> Result<()> {
        self.update_component::<AttachmentView>(|v| v.companion.open())
    }

    #[napi]
    pub fn translate_other_anchor(&mut self, x: f64) -> Result<()> {
        self.update_component::<AttachmentView>(|v| v.other_offset = x as f32)
    }

    #[napi]
    pub fn translate_attachment_anchor(&mut self, x: f64, y: f64) -> Result<()> {
        self.update_component::<AttachmentView>(|v| v.offset = [x as f32, y as f32])
    }
}
