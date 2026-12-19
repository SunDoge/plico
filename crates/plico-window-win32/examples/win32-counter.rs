#[cfg(target_os = "windows")]
fn main() -> Result<(), snafu::Whatever> {
    use plico_tree::prelude::*;
    #[derive(Default)]
    struct Counter {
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
                if button("Increment").primary().show(ui).clicked() {
                    self.count += 1;
                }
            });
        }
    }
    plico_window_win32::run_source(
        TreeSource::new(Counter::default()),
        plico_renderer::WindowOptions::new()
            .title("Plico Win32")
            .initial_inner_size(420, 240),
    )
}
#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("This example requires Windows.");
}
