use plico_tree::prelude::*;

#[derive(Default)]
pub struct Counter {
    count: u32,
    name: String,
}
impl TreeView for Counter {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(24.).gap(12.).show(ui, |ui| {
            text_input("Name", &mut self.name).show(ui);
            text(format!("{} · {}", self.name, self.count)).show(ui);
            button("Increment").primary().on_click(|| self.count += 1).show(ui);
        });
    }
}
