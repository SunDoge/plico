use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::prelude::*;
use plico_runtime::HostView;

use crate::session::Session;

#[derive(Default)]
struct Controls {
    clicks: usize,
}

impl HostView for Controls {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(180.)
            .height(150.)
            .cursor(CursorStyle::Crosshair)
            .children(|cx| {
                if button(cx).text("Save").width(90.).height(40.).clicked() {
                    self.clicks += 1;
                }
                column(cx)
                    .absolute(5., 5.)
                    .width(20.)
                    .height(20.)
                    .cursor(CursorStyle::Wait)
                    .end();
            });
    }
}

struct ScrollArea;
impl HostView for ScrollArea {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(200.)
            .height(160.)
            .scroll_y(true)
            .children(|cx| {
                column(cx)
                    .width_percent(100.)
                    .height(320.)
                    .shrink(0.)
                    .cursor(CursorStyle::Move)
                    .end();
            });
    }
}

#[napi]
pub fn mount_cursor_controls() -> Result<Session> {
    Session::mount_component(Controls::default(), 320, 220)
}

#[napi]
pub fn mount_scroll_cursor() -> Result<Session> {
    Session::mount_component(ScrollArea, 320, 240)
}

#[napi]
impl Session {
    #[napi]
    pub fn pointer_cursor(&self) -> String {
        format!("{:?}", self.tester.pointer_cursor())
    }

    #[napi]
    pub fn cursor_control_clicks(&self) -> Result<u32> {
        Ok(self.component::<Controls>()?.clicks as u32)
    }
}
