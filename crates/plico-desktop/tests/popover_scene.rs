#![cfg(feature = "wgpu")]

use std::time::Duration;

use plico_renderer::{PaintCommand, Scene, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct GlassMenu {
    open: bool,
    builds: usize,
}

impl TreeView for GlassMenu {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.builds += 1;
        column()
            .size_full()
            .align(Align::Center)
            .justify(Justify::Center)
            .clip(true)
            .show(ui, |ui| {
                row().absolute(20., 55.).gap(8.).show(ui, |ui| {
                    for color in [0xfac2b4, 0xf5e8aa, 0xbcddef] {
                        box_()
                            .key(color)
                            .size(96., 135.)
                            .radius(12.)
                            .background(Color::Literal(color))
                            .show(ui);
                    }
                });
                menu("Options", &mut self.open)
                    .glass()
                    .over_anchor(true)
                    .show(
                        ui,
                        &["Rename", "Duplicate", "Share"].map(|label| MenuItem::new(label, label)),
                    );
            });
    }
}

fn shader_sizes(scene: &Scene) -> Vec<[f32; 2]> {
    scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Shader { effect, .. } => Some(effect.logical_size()),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn retained_glass_popup_matches_flat_scene_through_reversal() {
    let mut ui = TreeTester::with_viewport(GlassMenu::default(), Size::new(360., 260.));
    let mut incremental = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    let mut full = pollster::block_on(plico_wgpu::Renderer::new()).unwrap();
    full.force_no_occlusion_culling(true);
    ui.click("Options");
    let initial_bounds = ui
        .semantics()
        .node_by_role(SemanticRole::Menu, "Options", None)
        .unwrap()
        .bounds;
    let mut previous_canvas = None;
    let mut changed_canvas = false;
    let mut paint_only = false;
    for (delta, open) in [
        (32, None),
        (48, None),
        (44, None),
        (56, None),
        (40, Some(false)),
        (40, None),
        (45, Some(true)),
        (80, None),
        (750, None),
        (0, Some(false)),
        (800, None),
    ] {
        if let Some(open) = open {
            ui.source.update(|view| view.open = open);
            ui.frame();
        }
        let builds = ui.view().builds;
        ui.advance(Duration::from_millis(delta));
        if let Some(panel) = ui
            .semantics()
            .node_by_role(SemanticRole::Menu, "Options", None)
        {
            assert_eq!(panel.bounds, initial_bounds);
        }
        let canvas = shader_sizes(&ui.scene);
        if !canvas.is_empty() {
            if let Some(previous) = previous_canvas.replace(canvas.clone()) {
                changed_canvas |= previous != canvas;
            }
            paint_only |= ui.view().builds == builds
                && ui.source.tree.last_layout_runs() == 0
                && ui.source.tree.last_paint_runs() > 0;
        }
        let cached = incremental
            .render_scene(&ui.scene, [360, 260], [1.; 4], true)
            .unwrap();
        let uncached = full
            .render_scene(&ui.scene.flattened(), [360, 260], [1.; 4], false)
            .unwrap();
        assert!(
            cached == uncached,
            "retained popup pixels changed at {delta} ms, open={open:?}"
        );
    }
    assert!(changed_canvas && paint_only);
    assert!(!ui.view().open);
    assert!(ui.settle_for(40, Duration::from_millis(16)));
}
