use plico::{KeyEvent, KeyPhase, Modifiers, Shortcut, prelude::*};
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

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

#[test]
fn a_nested_binding_wins_and_redeclaration_removes_it() {
    let mut ui = Tester::new(
        Scopes {
            nested: true,
            ..Default::default()
        },
        300,
        200,
    )
    .unwrap();
    ui.click("Inside").unwrap();
    ui.key("F8").unwrap();
    assert_eq!(ui.view().activations, ["nested"]);
    let mut key = KeyEvent::logical(KeyPhase::Down, "F8", Modifiers::empty());
    key.repeat = true;
    ui.execute(Command::KeyEvent { event: key }).unwrap();
    ui.update_view(|view| view.nested = false).unwrap();
    ui.key("F8").unwrap();
    assert_eq!(ui.view().activations, ["nested", "root"]);
}
