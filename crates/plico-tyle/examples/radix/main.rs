mod demo;
use plico_tyle::desktop;

#[cfg(feature = "watch")]
mod live {
    use super::{demo, desktop};
    use plico_tree::prelude::*;
    use plico_tyle::LiveScript;
    use std::time::Instant;

    pub struct Window(pub LiveScript<demo::Settings>);

    impl TreeView for Window {
        fn theme(&self) -> Theme {
            self.0.theme()
        }

        fn set_wake_callback(&mut self, wake: desktop::WakeCallback) {
            self.0.set_wake_callback(wake);
        }

        fn poll_updates(&mut self) -> bool {
            let start = Instant::now();
            if !self.0.poll_updates() {
                return false;
            }
            if let Some(error) = self.0.reload_error() {
                eprintln!("{error}");
            } else {
                eprintln!(
                    "Radix reload {:.3} ms ({} syntax cache hits)",
                    start.elapsed().as_secs_f64() * 1000.,
                    self.0.syntax_cache_hits().unwrap_or_default()
                );
            }
            true
        }

        fn show(&mut self, ui: &mut Ui<'_>) {
            self.0.show(ui);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "watch")]
    let view = live::Window(plico_tyle::LiveScript::open_package(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        "tyle/examples/settings",
        &["tyle/radix"],
        demo::Settings::default(),
        demo::primitives()?,
    )?);
    #[cfg(not(feature = "watch"))]
    let view = demo::view()?;
    desktop::run_tree(
        view,
        desktop::WindowOptions::new()
            .title("Radix · Plico + Tyle")
            .initial_inner_size(620, 670),
    )?;
    Ok(())
}
