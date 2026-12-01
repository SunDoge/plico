use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::prelude::*;
use plico_runtime::HostView;

use crate::session::Session;

struct Toolbar;
impl HostView for Toolbar {
    fn show(&mut self, cx: &mut UiContext) {
        toolbar(cx).children(|cx| {
            button(cx).text("Leading");
            toolbar_spacer(cx);
            button(cx).text("Trailing");
        });
    }
}

#[derive(Default)]
struct Commands {
    pinned: bool,
    locked: bool,
    menu: plico::PopoverState,
    saved: usize,
    exported: usize,
    duplicated: usize,
    wraps: bool,
}

impl HostView for Commands {
    #[plico::component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        use plico::prelude::*;
        column(cx).children(|cx| {
            toolbar(cx)
                .aria_label("File actions")
                .wrap(self.wraps)
                .children(|cx| {
                    if button(cx).text("Save").clicked() {
                        self.saved += 1;
                    }
                    toolbar_spacer(cx);
                    toggle_group(cx, "Flags").children(|cx| {
                        toggle_button(cx, "Keep pinned", &mut self.pinned).response();
                        toggle_button(cx, "Locked", &mut self.locked)
                            .disabled(true)
                            .response();
                    });
                    menu(cx, &mut self.menu, "Export format")
                        .ghost_trigger()
                        .children(|cx| {
                            if menu_item(cx, "Export as PDF").clicked() {
                                self.exported += 1;
                            }
                        });
                    if button(cx).text("Duplicate").clicked() {
                        self.duplicated += 1;
                    }
                });
            button(cx).text("Outside");
        });
    }
}

#[napi]
pub fn mount_toolbar_commands(width: u32, height: u32, wraps: bool) -> Result<Session> {
    Session::mount_component(
        Commands {
            wraps,
            ..Default::default()
        },
        width,
        height,
    )
}

#[napi]
pub fn mount_toolbar_spacer() -> Result<Session> {
    Session::mount_component(Toolbar, 400, 200)
}

#[napi(object, object_from_js = false)]
pub struct ToolbarState {
    pub pinned: bool,
    pub saved: u32,
    pub exported: u32,
    pub duplicated: u32,
    pub menu_open: bool,
}

#[napi]
impl Session {
    #[napi]
    pub fn toolbar_state(&self) -> Result<ToolbarState> {
        let state = self.component::<Commands>()?;
        Ok(ToolbarState {
            pinned: state.pinned,
            saved: state.saved as u32,
            exported: state.exported as u32,
            duplicated: state.duplicated as u32,
            menu_open: state.menu.is_open(),
        })
    }
}
