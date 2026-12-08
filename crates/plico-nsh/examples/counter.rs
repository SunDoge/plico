//! Minimal native NSH proof, using only ordinary Plico application code.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use plico_nsh::native::{platform, root_with_viewport};
use plico_tree::prelude::*;

struct Counter {
    count: u32,
    extra: bool,
    disabled: bool,
    rows: Vec<u64>,
}

impl Default for Counter {
    fn default() -> Self {
        Self {
            count: 0,
            extra: false,
            disabled: false,
            rows: vec![1, 2],
        }
    }
}

impl TreeView for Counter {
    fn theme(&self) -> Theme {
        Theme::default()
    }

    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(24.).gap(14.).width_full().show(ui, |ui| {
            text("Plico / NSH").font_size(24.).show(ui);
            text(format!("Count: {}", self.count)).show(ui);
            row().gap(12.).show(ui, |ui| {
                if button("Increment").disabled(self.disabled).primary().show(ui).clicked() {
                    self.count += 1;
                    ui.request_rebuild();
                }
                if button("Toggle extra").show(ui).clicked() {
                    self.extra = !self.extra;
                    ui.request_rebuild();
                }
            });
            if self.extra && button("Extra action").show(ui).clicked() {
                self.count += 10;
                ui.request_rebuild();
            }
            row().gap(12.).show(ui, |ui| {
                if button("Reverse items").show(ui).clicked() {
                    self.rows.reverse();
                    ui.request_rebuild();
                }
                if button(if self.disabled { "Enable increment" } else { "Disable increment" }).show(ui).clicked() {
                    self.disabled = !self.disabled;
                    ui.request_rebuild();
                }
            });
            row().gap(12.).show(ui, |ui| {
                for id in &self.rows {
                    text(format!("Item {id}")).key(*id).show(ui);
                }
            });
        });
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> impl std::process::Termination {
    platform::run_app(
        platform::AppSource::Rust(root_with_viewport(Counter::default, 480., 360.)),
        platform::AppOptions {
            app_id: "dev.plico.nsh-counter".to_owned(),
            title: "Plico / NSH counter".to_owned(),
            size: (480, 360),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("The NSH counter example requires Linux, macOS or Windows");
