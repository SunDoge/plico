use super::*;
use plico::{Modifiers, Shortcut};

#[derive(Debug)]
pub(super) struct Scopes {
    nested: bool,
    activations: Vec<&'static str>,
}

const NEXT: &[Shortcut] = &[Shortcut::new("F8", Modifiers::empty())];

impl Scopes {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        if ui.scoped_shortcuts(NEXT).is_some() {
            self.activations.push("root");
        }
        ui.memo(self.nested, |ui| {
            column().show(ui, |ui| {
                if self.nested && ui.scoped_shortcuts(NEXT).is_some() {
                    self.activations.push("nested");
                }
                button("Inside").show(ui);
            });
        });
    }
}

#[tyle::export]
pub fn mount_scoped_shortcuts() {
    let view = Fixture::ScopedShortcuts(Scopes {
        nested: true,
        activations: Vec::new(),
    });
    mount(view, Size::new(300., 200.))
}

#[tyle::export]
pub fn shortcut_activations() -> Vec<String> {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        Fixture::ScopedShortcuts(view) => {
            view.activations.iter().map(|name| (*name).into()).collect()
        }
        _ => panic!("mount scoped shortcuts first"),
    })
}

#[tyle::export]
pub fn remove_nested_shortcut() {
    update(|view| match view {
        Fixture::ScopedShortcuts(view) => view.nested = false,
        _ => panic!("mount scoped shortcuts first"),
    });
}
