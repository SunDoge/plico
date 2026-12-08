use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

pub(super) enum Fixture {
    Spacer,
    Commands(Commands),
}

impl Fixture {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        match self {
            Self::Spacer => {
                toolbar().show(ui, |ui| {
                    button("Leading").ghost().show(ui);
                    spacer().show(ui);
                    button("Trailing").ghost().show(ui);
                });
            }
            Self::Commands(commands) => commands.show(ui),
        }
    }
}

#[derive(Default)]
pub(super) struct Commands {
    pinned: bool,
    locked: bool,
    menu: bool,
    saved: u32,
    exported: u32,
    duplicated: u32,
    wraps: bool,
}

impl Commands {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().width_full().show(ui, |ui| {
            toolbar().aria_label("File actions").wrap(self.wraps).show(ui, |ui| {
                if button("Save").ghost().show(ui).clicked() {
                    self.saved += 1;
                }
                spacer().show(ui);
                row().gap(4.).group("Flags").show(ui, |ui| {
                    toggle_button("Keep pinned", &mut self.pinned).show(ui);
                    toggle_button("Locked", &mut self.locked).disabled(true).show(ui);
                });
                if menu("Export format", &mut self.menu)
                    .show(ui, &[MenuItem::new("Export as PDF", "Export as PDF")]).is_some()
                {
                    self.exported += 1;
                }
                if button("Duplicate").ghost().show(ui).clicked() {
                    self.duplicated += 1;
                }
            });
            button("Outside").show(ui);
        });
    }
}

#[napi]
pub fn mount_toolbar_commands(width: u32, height: u32, wraps: bool) -> Result<TreeSession> {
    if width == 0 || height == 0 {
        return Err(Error::from_reason("viewport size must be positive"));
    }
    let view = Controls::Toolbar(Fixture::Commands(Commands {
        wraps,
        ..Default::default()
    }));
    Ok(TreeSession::mount(TreeTester::with_viewport(
        view,
        Size::new(width as f32, height as f32),
    )))
}

#[napi]
pub fn mount_toolbar_spacer() -> TreeSession {
    let view = Controls::Toolbar(Fixture::Spacer);
    TreeSession::mount(TreeTester::with_viewport(view, Size::new(400., 200.)))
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
impl TreeSession {
    #[napi]
    pub fn toolbar_state(&self) -> Result<ToolbarState> {
        let Controls::Toolbar(Fixture::Commands(state)) = self.tester.view() else {
            return Err(Error::from_reason(
                "operation requires a toolbar command fixture",
            ));
        };
        Ok(ToolbarState {
            pinned: state.pinned,
            saved: state.saved,
            exported: state.exported,
            duplicated: state.duplicated,
            menu_open: state.menu,
        })
    }
}
