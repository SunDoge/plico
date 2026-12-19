use plico_tree::prelude::*;
use plico_tyle::{LiveScript, NativeComponents, desktop};

#[derive(Clone, tyle::Tyle)]
struct Counter {
    count: i64,
}

#[derive(tyle::Tyle)]
struct Reset {
    label: String,
    enabled: bool,
}

struct Window(LiveScript<Counter>);

impl TreeView for Window {
    fn set_wake_callback(&mut self, wake: desktop::WakeCallback) {
        self.0.set_wake_callback(wake);
    }

    fn poll_updates(&mut self) -> bool {
        let changed = self.0.poll_updates();
        if changed && let Some(error) = self.0.reload_error() {
            eprintln!("{error}");
        }
        changed
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(16.).show(ui, |ui| {
            text("Edit examples/hybrid.tyl to reload").show(ui);
            self.0.script.component().show(ui);
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut components = NativeComponents::default();
    components.register("reset", |ui, props: &Reset| {
        button(&props.label)
            .disabled(!props.enabled)
            .show(ui)
            .clicked()
            .then(|| "reset".into())
    })?;
    let script = LiveScript::open(
        concat!(env!("CARGO_MANIFEST_DIR"), "/examples/hybrid.tyl"),
        Counter { count: 0 },
        components,
    )?;
    desktop::run_source(
        TreeSource::new(Window(script)),
        desktop::WindowOptions::new()
            .title("Rust + Tyle")
            .initial_inner_size(420, 230),
    )?;
    Ok(())
}
