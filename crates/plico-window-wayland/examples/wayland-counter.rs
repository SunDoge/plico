#[cfg(target_os = "linux")]
fn main() -> Result<(), snafu::Whatever> {
    use plico_tree::{TreeView, Ui, prelude::*};
    #[derive(Default)]
    struct Counter {
        count: u32,
        enabled: bool,
        query: String,
    }
    impl TreeView for Counter {
        #[plico_tree::component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().padding(24.).gap(16.).show(ui, |ui| {
                text("Plico on Wayland").font_size(24.).weight(600).show(ui);
                fmt!("Count: {}", self.count).font_size(18.).show(ui);
                if button("Increment").primary().show(ui).clicked() {
                    self.count += 1;
                }
                switch("Notifications", &mut self.enabled).show(ui);
                text_input("Search", &mut self.query)
                    .placeholder("Type here")
                    .show(ui);
            });
        }
    }
    plico_window_wayland::run(
        plico_renderer::WindowOptions::new()
            .title("Plico Wayland")
            .decorations(false)
            .initial_inner_size(560, 380),
        Counter::default(),
    )
}
#[cfg(not(target_os = "linux"))]
fn main() {}
