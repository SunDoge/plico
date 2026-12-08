use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::FrameSource;
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

pub(super) enum CursorDemo {
    Controls { clicks: u32 },
    ScrollArea,
}

impl CursorDemo {
    #[rustfmt::skip]
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        match self {
            Self::Controls { clicks } => {
                column().size(180., 150.).cursor(CursorStyle::Crosshair).show(ui, |ui| {
                    if button("Save").size(90., 40.).show(ui).clicked() {
                        *clicks += 1;
                    }
                    box_().absolute(5., 5.).size(20., 20.).cursor(CursorStyle::Wait).show(ui);
                });
            }
            Self::ScrollArea => {
                scroll().size(200., 160.).show(ui, |ui| {
                    column().width_full().height(320.).shrink(0.).cursor(CursorStyle::Move).show(ui, |ui| {
                        text("Start of content").show(ui);
                    });
                });
            }
        }
    }
}

#[napi]
pub fn mount_cursor_controls() -> TreeSession {
    TreeSession::mount(TreeTester::with_viewport(
        Controls::Cursor(CursorDemo::Controls { clicks: 0 }),
        Size::new(320., 220.),
    ))
}

#[napi]
pub fn mount_scroll_cursor() -> TreeSession {
    TreeSession::mount(TreeTester::with_viewport(
        Controls::Cursor(CursorDemo::ScrollArea),
        Size::new(320., 240.),
    ))
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn pointer_cursor(&self) -> String {
        format!("{:?}", self.tester.source.pointer_cursor())
    }

    #[napi]
    pub fn cursor_control_clicks(&self) -> Result<u32> {
        let Controls::Cursor(CursorDemo::Controls { clicks }) = self.tester.view() else {
            return Err(Error::from_reason(
                "session does not contain cursor controls",
            ));
        };
        Ok(*clicks)
    }
}
