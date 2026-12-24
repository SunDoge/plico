use super::{Fixture as View, UI, mount};
use plico_tree::{Size, prelude::*};

#[derive(Debug)]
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

#[derive(Debug, Default, Clone, tyle::Tyle)]
pub struct Commands {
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

#[tyle::export]
pub fn mount_toolbar_commands(width: u32, height: u32, wraps: bool) {
    assert!(width > 0 && height > 0);
    let view = View::Toolbar(Fixture::Commands(Commands {
        wraps,
        ..Default::default()
    }));
    mount(view, Size::new(width as f32, height as f32))
}

#[tyle::export]
pub fn mount_toolbar_spacer() {
    let view = View::Toolbar(Fixture::Spacer);
    mount(view, Size::new(400., 200.))
}

#[tyle::export]
pub fn toolbar_state() -> Commands {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        View::Toolbar(Fixture::Commands(state)) => state.clone(),
        _ => panic!("mount toolbar commands first"),
    })
}
