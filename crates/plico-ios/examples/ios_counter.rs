#[cfg(target_os = "ios")]
use plico_tree::prelude::*;

#[cfg(target_os = "ios")]
#[derive(Default)]
struct Counter(u32);
#[cfg(target_os = "ios")]
impl TreeView for Counter {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .size_full()
            .align(Align::Center)
            .justify(Justify::Center)
            .gap(20.)
            .show(ui, |ui| {
                text("Plico").font_size(32.).show(ui);
                fmt!("Count  {}", self.0).font_size(24.).show(ui);
                if button("Increment")
                    .primary()
                    .width(220.)
                    .height(60.)
                    .show(ui)
                    .clicked()
                {
                    self.0 += 1;
                }
                if button("Reset").width(220.).height(48.).show(ui).clicked() {
                    self.0 = 0;
                }
            });
    }
}

#[cfg(target_os = "ios")]
fn main() {
    let font = include_bytes!("../../../backend/examples/web-preview/public/DejaVuSans.ttf");
    plico_ios::run(Counter::default(), font).expect("iOS event loop");
}

#[cfg(not(target_os = "ios"))]
fn main() {
    eprintln!("Build this example for iOS. See crates/plico-ios/README.md.");
}
