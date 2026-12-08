//! A synchronous component whose private state survives redeclaration.
use plico_tree::{TreeTester, prelude::*};

fn counter() -> impl Component<Response = ()> {
    component_view(|ui| {
        ui.local(
            || 0_u32,
            |count, ui| {
                column().gap(12.).padding(24.).show(ui, |ui| {
                    if button("Increment").show(ui).clicked() {
                        *count += 1;
                        ui.request_rebuild();
                    }
                    text_fmt(format_args!("Count: {count}")).show(ui);
                });
            },
        );
    })
}

struct Demo;

impl TreeView for Demo {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        counter().show(ui);
    }
}

fn main() {
    let mut ui = TreeTester::new(Demo);
    assert!(ui.has_text("Count: 0"));
    ui.click("Increment");
    ui.source.request_rebuild();
    ui.frame();
    assert!(ui.has_text("Count: 1"));
    println!("Private counter state survives a forced declaration.");
}
