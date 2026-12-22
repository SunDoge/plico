#[path = "../examples/tyle/demo.rs"]
mod demo;
use plico_material::{self as m3, Card, MaterialTheme, Palette, Type};
use plico_tree::{Size, TreeTester, prelude::*};

#[test]
fn sync_actions() {
    let mut t = TreeTester::with_viewport(
        demo::page(MaterialTheme::default().light).unwrap(),
        Size::new(400., 480.),
    );
    assert!(t.view().error().is_none());
    assert!(t.has_text("18 of 30 photos"));
    t.click_button("Sync now");
    assert!(t.has_text("All photos synced"));
    assert!(
        t.node(plico_renderer::SemanticRole::Button, "Sync now")
            .disabled
    );
    assert!(t.view().state().done);
    t.click_button("Reset");
    assert!(!t.view().state().done);
    assert!(t.has_text("18 of 30 photos"));
    assert!(
        !t.node(plico_renderer::SemanticRole::Button, "Sync now")
            .disabled
    );
}

struct Reference(Palette);

impl TreeView for Reference {
    fn theme(&self) -> Theme {
        self.0.theme
    }
    #[component]
    fn show(&mut self, ui: &mut Ui) {
        let p = self.0;
        p.provide(ui, |ui| {
            column().size_full().background(p.surface).show(ui, |ui| {
                m3::app_bar(
                    "Cloud library",
                    |_| {},
                    |ui| {
                        button("Reset").ghost().show(ui);
                    },
                )
                .show(ui);
                column().width_full().padding(16.).gap(16.).show(ui, |ui| {
                    Card::Filled.show(ui, |ui| {
                        row().align(Align::Center).gap(16.).show(ui, |ui| {
                            m3::circular_progress("Storage", Some(0.72)).show(ui);
                            column().show(ui, |ui| {
                                Type::TitleMedium
                                    .text("72 GB of 100 GB")
                                    .color(p.on_surface)
                                    .show(ui);
                                Type::BodyMedium
                                    .text("Personal storage")
                                    .color(p.on_surface_variant)
                                    .show(ui);
                            });
                        });
                    });
                    Card::Elevated.show(ui, |ui| {
                        Type::TitleMedium
                            .text("Camera uploads")
                            .color(p.on_surface)
                            .show(ui);
                        m3::linear_progress("Upload", Some(0.6)).show(ui);
                        row()
                            .align(Align::Center)
                            .width_full()
                            .justify(Justify::SpaceBetween)
                            .show(ui, |ui| {
                                Type::BodyMedium
                                    .text("18 of 30 photos")
                                    .color(p.on_surface_variant)
                                    .show(ui);
                                button("Sync now").primary().show(ui);
                            });
                    });
                    Card::Outlined.show(ui, |ui| {
                        Type::TitleMedium
                            .text("Offline access")
                            .color(p.on_surface)
                            .show(ui);
                        Type::BodyMedium
                            .text("Starred files stay available on this device.")
                            .color(p.on_surface_variant)
                            .show(ui);
                    });
                });
            });
        });
    }
}

#[test]
fn matches_native_layout() {
    compare(false);
}

#[test]
#[ignore = "requires a wgpu adapter and writes comparison PNGs"]
fn capture_material() {
    compare(true);
}

fn compare(capture: bool) {
    use plico_renderer::SemanticRole::{Button, ProgressBar};
    let theme = MaterialTheme::default();
    for (mode, p) in [("light", theme.light), ("dark", theme.dark)] {
        let size = Size::new(400., 480.);
        let mut native = TreeTester::with_viewport(Reference(p), size);
        let mut script = TreeTester::with_viewport(demo::page(p).unwrap(), size);
        if capture {
            use plico_desktop::{CaptureOptions, CaptureSession};
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reports/m3");
            std::fs::create_dir_all(&dir).unwrap();
            let options = CaptureOptions::new(400, 480);
            let a = CaptureSession::default()
                .render(&mut native.source, options)
                .unwrap();
            let b = CaptureSession::default()
                .render(&mut script.source, options)
                .unwrap();
            a.write_png(dir.join(format!("{mode}-rust.png"))).unwrap();
            b.write_png(dir.join(format!("{mode}-tyle.png"))).unwrap();
            let changed = a
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(b.rgba().as_chunks::<4>().0.iter())
                .filter(|(x, y)| x != y)
                .count();
            assert_eq!(changed, 0, "{mode} changed pixels");
        }
        for (role, label) in [
            (Button, "Reset"),
            (Button, "Sync now"),
            (ProgressBar, "Storage"),
            (ProgressBar, "Upload"),
        ] {
            assert_eq!(
                native.node_bounds(role, label),
                script.node_bounds(role, label),
                "{mode} {label}"
            );
        }
    }
}
