use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::{Modifiers, Shortcut};
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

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

#[napi]
pub fn mount_scoped_shortcuts() -> TreeSession {
    let view = Controls::ScopedShortcuts(Scopes {
        nested: true,
        activations: Vec::new(),
    });
    TreeSession::mount(TreeTester::with_viewport(view, Size::new(300., 200.)))
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn shortcut_activations(&self) -> Result<Vec<String>> {
        let Controls::ScopedShortcuts(view) = self.tester.view() else {
            return Err(Error::from_reason(
                "operation requires the scoped shortcuts fixture",
            ));
        };
        Ok(view.activations.iter().map(|name| (*name).into()).collect())
    }

    #[napi]
    pub fn remove_nested_shortcut(&mut self) -> Result<()> {
        let Controls::ScopedShortcuts(view) = self.tester.view_mut() else {
            return Err(Error::from_reason(
                "operation requires the scoped shortcuts fixture",
            ));
        };
        view.nested = false;
        self.tester.source.request_rebuild();
        self.tester.frame();
        Ok(())
    }
}
