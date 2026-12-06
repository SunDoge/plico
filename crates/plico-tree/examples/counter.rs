//! Runnable desktop counter example built with `plico-tree` + `plico-wgpu`.
//! Run: cargo run -p plico-tree --example counter

use plico_tree::prelude::*;

#[derive(Default)]
struct CounterApp {
    local_a: i32,
    local_b: i32,
    global: i32,
}

#[track_caller]
#[rustfmt::skip]
fn counter(ui: &mut Ui<'_>, title: &str, count: &mut i32) {
    ui.scope(|ui| {
        column().min_width(0.).grow(1.).padding(16.).gap(12.).radius(12.).background(Color::Panel)
            .border(1., Color::Border).show(ui, |ui| {
                text(title).font_size(16.).weight(600).show(ui);
                fmt!("{count}").font_size(36.).show(ui);
                row().gap(8.).wrap(true).show(ui, |ui| {
                    if button("−").ghost().show(ui).clicked() {
                        *count -= 1;
                    }
                    if button("+").primary().show(ui).clicked() {
                        *count += 1;
                    }
                    if button("Reset").show(ui).clicked() {
                        *count = 0;
                    }
                });
            });
    });
}

impl TreeView for CounterApp {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(24.).gap(16.).show(ui, |ui| {
            row().width_full().grow(1.).gap(16.).show(ui, |ui| {
                counter(ui, "Local A · application state", &mut self.local_a);
                counter(ui, "Local B · application state", &mut self.local_b);
            });
            row().width_full().grow(1.).gap(16.).show(ui, |ui| {
                counter(ui, "Global A · shared state", &mut self.global);
                counter(ui, "Global B · shared state", &mut self.global);
            });
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_source(
        TreeSource::new(CounterApp::default()),
        plico_desktop::WindowOptions::new()
            .title("Plico Tree · Local and global counters")
            .initial_inner_size(640, 480)
            .min_inner_size(560, 440),
    )
}
