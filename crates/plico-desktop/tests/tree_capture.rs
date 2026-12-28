//! Tree behavior that needs a real desktop capture backend.
#![cfg(feature = "wgpu")]

use plico_tree::testing::prelude::*;

use plico_desktop::{CaptureOptions, CaptureSession};

#[test]
fn real_wgpu_offscreen_capture_renders_and_updates_on_click() {
    let mut ui =
        TreeTester::render_with((400., 240.), Default::default(), |state: &mut u32, ui| {
            column().padding(20.).gap(12.).show(ui, |ui| {
                fmt!("Count: {}", *state).font_size(20.).show(ui);
                button("Increment")
                    .primary()
                    .on_click(|| *state += 1)
                    .show(ui);
            });
        });
    let options = CaptureOptions::new(400, 240);
    let mut capture = CaptureSession::default();
    let before = capture.render(&mut ui.source, options).unwrap();
    assert_eq!((before.width(), before.height()), (400, 240));
    let (pixels, _) = before.rgba().as_chunks::<4>();
    assert!(pixels.iter().any(|pixel| pixel != &pixels[0]));

    ui.click_button("Increment");
    assert_eq!(ui.source.view.model, 1);
    let after = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(before.rgba(), after.rgba());
}

#[test]
fn wgpu_composites_glass_during_the_fade_and_reduced_motion_snaps() {
    #[rustfmt::skip]
    fn draw_glass_dialog(open: &mut bool, ui: &mut Ui<'_>) {
        row().size_full().show(ui, |ui| {
            box_().grow(1.).height_full().background(Color::Literal(0xed5429)).show(ui);
            box_().grow(1.).height_full().background(Color::Literal(0x135acc)).show(ui);
        });
        modal("Glass", *open).material(LiquidGlass::regular()).show(ui, |ui| {
            text("Glass panel").show(ui);
            box_().height(100.).show(ui);
        });
    }
    let mut ui = TreeTester::render_with((400., 300.), true, draw_glass_dialog);
    let mut capture = CaptureSession::default();
    let options = CaptureOptions::new(400, 300);
    let initial = capture.render(&mut ui.source, options).unwrap();
    ui.advance(Duration::from_millis(50));
    plico_renderer::assert_draws!(ui.scene, PaintCommand::Shader { .. });
    let moving = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(initial.rgba(), moving.rgba());

    ui.set_reduced_motion(true);
    assert!(!ui.frame_pending());
    let rest = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(moving.rgba(), rest.rgba());
    ui.set_model(false);
    assert_eq!(capture.render(&mut ui.source, options).unwrap(), initial);
}

#[test]
fn wgpu_replays_shader_and_removes_the_cached_tooltip_on_escape() {
    static GREEN: plico::ShaderAsset = plico::ShaderAsset::new(
        "fn plico_effect(uv: vec2<f32>) -> vec4<f32> {return vec4<f32>(0.0,1.0,0.0,1.0);}",
    );
    let mut ui = TreeTester::render((400., 240.), |ui| {
        column().padding(20.).align(Align::Start).show(ui, |ui| {
            shader(&GREEN).size(240., 70.).show(ui).unwrap();
            button("Help").tooltip("Help on a shader screen").show(ui);
        });
    });
    let mut capture = CaptureSession::default();
    let options = CaptureOptions::new(400, 240);
    let baseline = capture.render(&mut ui.source, options).unwrap();
    let target = ui.expect("Help").id;
    ui.focus(target);
    let [l, t, _, b] = ui.node_bounds(SemanticRole::Tooltip, "Help on a shader screen");
    let x = l as u32 + 4;
    let y = ((t + b) * 0.5) as u32;
    let shown = capture.render(&mut ui.source, options).unwrap();
    assert_ne!(shown.pixel(x, y), baseline.pixel(x, y));
    let repeated = capture.render(&mut ui.source, options).unwrap();
    assert_eq!(repeated, shown);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    ui.press_key("Escape");
    let hidden = capture.render(&mut ui.source, options).unwrap();
    assert_eq!(hidden.pixel(x, y), baseline.pixel(x, y));
}
