use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::{Modifiers, Shortcut, prelude::*};
use plico_runtime::HostView;

use crate::session::Session;

#[derive(Default)]
struct Scopes {
    nested: bool,
    activations: Vec<&'static str>,
}
const NEXT: &[Shortcut] = &[Shortcut::new("F8", Modifiers::empty())];
impl HostView for Scopes {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        if cx.scoped_shortcuts(NEXT).is_some() {
            self.activations.push("root");
        }
        column(cx).children(|cx| {
            if self.nested && cx.scoped_shortcuts(NEXT).is_some() {
                self.activations.push("nested");
            }
            button(cx).text("Inside");
        });
    }
}

#[napi]
pub fn mount_scoped_shortcuts() -> Result<Session> {
    Session::mount_component(
        Scopes {
            nested: true,
            ..Default::default()
        },
        300,
        200,
    )
}

#[napi]
impl Session {
    #[napi]
    pub fn shortcut_activations(&self) -> Result<Vec<String>> {
        Ok(self
            .component::<Scopes>()?
            .activations
            .iter()
            .map(|name| (*name).into())
            .collect())
    }

    #[napi]
    pub fn remove_nested_shortcut(&mut self) -> Result<()> {
        self.update_component(|view: &mut Scopes| view.nested = false)
    }
}
