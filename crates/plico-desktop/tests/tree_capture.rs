//! Tree behavior that needs a real desktop capture backend.
#![cfg(feature = "wgpu")]

use std::time::Duration;

use plico::DisplayPreferences;
use plico_desktop::{CaptureOptions, CaptureSession};
use plico_renderer::{FrameSource, PaintCommand, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

#[test]
fn real_wgpu_offscreen_capture_renders_and_updates_on_click() {
    #[derive(Default)]
    struct Counter(u32);

    impl TreeView for Counter {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().padding(20.).gap(12.).show(ui, |ui| {
                fmt!("Count: {}", self.0).font_size(20.).show(ui);
                if button("Increment").primary().show(ui).clicked() {
                    self.0 += 1;
                }
            });
        }
    }

    let mut ui = TreeTester::with_viewport(Counter::default(), Size::new(400., 240.));
    let options = CaptureOptions::new(400, 240);
    let mut capture = CaptureSession::default();
    let before = capture.render(&mut ui.source, options).unwrap();
    assert_eq!((before.width(), before.height()), (400, 240));
    let (pixels, _) = before.rgba().as_chunks::<4>();
    assert!(pixels.iter().any(|pixel| pixel != &pixels[0]));

    ui.click_button("Increment");
    assert_eq!(ui.source.view.0, 1);
    let after = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(before.rgba(), after.rgba());
}

#[test]
fn wgpu_composites_glass_during_the_fade_and_reduced_motion_snaps() {
    struct Glass(bool);
    impl TreeView for Glass {
        fn show(&mut self, ui: &mut Ui<'_>) {
            row().size_full().show(ui, |ui| {
                box_()
                    .grow(1.)
                    .height_full()
                    .background(Color::Literal(0xed5429))
                    .show(ui);
                box_()
                    .grow(1.)
                    .height_full()
                    .background(Color::Literal(0x135acc))
                    .show(ui);
            });
            modal("Glass", self.0)
                .material(LiquidGlass::regular())
                .show(ui, |ui| {
                    text("Glass panel").show(ui);
                    box_().height(100.).show(ui);
                });
        }
    }
    let mut ui = TreeTester::with_viewport(Glass(true), Size::new(400., 300.));
    let mut capture = CaptureSession::default();
    let options = CaptureOptions::new(400, 300);
    let initial = capture.render(&mut ui.source, options).unwrap();
    ui.advance(Duration::from_millis(50));
    let frame = ui.scene.flattened();
    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, PaintCommand::Shader { .. }))
    );
    let moving = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(initial.rgba(), moving.rgba());

    ui.source.tree.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    ui.frame();
    assert!(!ui.frame_pending());
    let rest = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(moving.rgba(), rest.rgba());
    ui.source.update(|view| view.0 = false);
    ui.frame();
    assert_eq!(capture.render(&mut ui.source, options).unwrap(), initial);
}

#[test]
fn wgpu_replays_shader_and_removes_the_cached_tooltip_on_escape() {
    static GREEN: plico::ShaderAsset = plico::ShaderAsset::new(
        "fn plico_effect(uv: vec2<f32>) -> vec4<f32> {return vec4<f32>(0.0,1.0,0.0,1.0);}",
    );
    struct Shaded;
    impl TreeView for Shaded {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().padding(20.).align(Align::Start).show(ui, |ui| {
                shader(&GREEN).width(240.).height(70.).show(ui).unwrap();
                button("Help").tooltip("Help on a shader screen").show(ui);
            });
        }
    }
    let mut ui = TreeTester::with_viewport(Shaded, Size::new(400., 240.));
    let mut capture = CaptureSession::default();
    let options = CaptureOptions::new(400, 240);
    let baseline = capture.render(&mut ui.source, options).unwrap();
    let target = ui.find("Help").unwrap().id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    ui.frame();
    let [l, t, _, b] = ui
        .semantics()
        .node_by_role(SemanticRole::Tooltip, "Help on a shader screen", None)
        .unwrap()
        .bounds;
    let index = ((l as usize + 4) + ((t + b) * 0.5) as usize * 400) * 4;
    let shown = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(
        shown.rgba()[index..index + 4],
        baseline.rgba()[index..index + 4]
    );
    let repeated = capture.render(&mut ui.source, options).unwrap();
    assert_eq!(repeated, shown);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.press_key("Escape");
    let hidden = capture.render(&mut ui.source, options).unwrap();
    assert_eq!(
        hidden.rgba()[index..index + 4],
        baseline.rgba()[index..index + 4]
    );
}
