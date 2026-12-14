use plico::{DisplayPreferences, ShaderAsset};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::{TreeTester, prelude::*};
use std::time::Duration;
static EFFECT: ShaderAsset = ShaderAsset::new(
    r#"
fn plico_effect(_uv: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(clamp(plico.resolution_time_scale.z, 0.0, 1.0), plico.values[0].y, 0.0, 1.0);
}
"#,
);
struct Demo {
    paused: bool,
    green: f32,
    shows: usize,
    invalid: bool,
    present: bool,
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            paused: false,
            green: 0.25,
            shows: 0,
            invalid: false,
            present: true,
        }
    }
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        if self.present {
            let asset = if self.invalid {
                &ShaderAsset::new("invalid WGSL")
            } else {
                &EFFECT
            };
            let _ = shader(asset)
                .width(32.)
                .height(32.)
                .radius(0.)
                .values(&[0., self.green, 0., 1.])
                .animated(true)
                .paused(self.paused)
                .show(ui);
        }
    }
}
fn pixel(s: &mut TreeSource<Demo>, text: &mut TextContext, scale: f64) -> [u8; 4] {
    let mut scene = Scene::default();
    s.render_frame(&mut scene, text, (32, 32), scale).unwrap();
    let size = (32. * scale) as u32;
    plico_shell::renderer::render_to_image(&scene, size, size, s.base_color())
        .unwrap()
        .get_pixel(size / 2, size / 2)
        .0
}
#[test]
fn actual_gpu_shader_uses_values_clock_and_pause_without_layout_or_redeclaration() {
    let clock = plico::VirtualClock::default();
    let mut s = TreeSource::with_clock(Demo::default(), clock.clone());
    let mut text = TextContext::new();
    assert_eq!(pixel(&mut s, &mut text, 1.), [0, 64, 0, 255]);
    assert!(s.has_anim());
    let shows = s.view().shows;
    clock.advance(Duration::from_millis(500)).unwrap();
    let color = pixel(&mut s, &mut text, 1.);
    assert!((color[0] as i32 - 128).abs() <= 1);
    assert_eq!(color[1], 64);
    assert_eq!(s.view().shows, shows);
    assert_eq!(s.tree.last_layout_runs(), 0);
    s.tree.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    let frozen = pixel(&mut s, &mut text, 1.);
    clock.advance(Duration::from_secs(2)).unwrap();
    assert_eq!(pixel(&mut s, &mut text, 1.), frozen);
    assert!(!s.has_anim());
    s.tree
        .set_display_preferences(DisplayPreferences::default());
    assert_eq!(pixel(&mut s, &mut text, 1.), frozen);
    assert!(s.has_anim());
    s.update(|view| view.paused = true);
    let paused = pixel(&mut s, &mut text, 1.);
    assert!(!s.has_anim());
    clock.advance(Duration::from_secs(3)).unwrap();
    assert_eq!(pixel(&mut s, &mut text, 2.), paused);
    s.update(|view| view.green = 0.75);
    let color = pixel(&mut s, &mut text, 2.);
    assert_eq!(color[1], 191);
    assert_eq!(s.tree.last_layout_runs(), 0);
    s.update(|view| view.invalid = true);
    assert_eq!(pixel(&mut s, &mut text, 1.)[1], 191);
    assert_eq!(s.tree.shader_diagnostics().count(), 1);
    s.update(|view| view.present = false);
    s.prepare_layout(&mut text, 32, 32).unwrap();
    assert_eq!(s.tree.shader_diagnostics().count(), 0);
    assert!(!s.has_anim());
}
#[test]
fn invalid_shader_parameters_are_rejected_at_declaration() {
    struct BadParams(&'static [f32]);
    impl TreeView for BadParams {
        fn show(&mut self, ui: &mut Ui<'_>) {
            assert!(shader(&EFFECT).values(self.0).show(ui).is_err());
        }
    }
    for values in [&[f32::NAN][..], &[0.; 257][..]] {
        let tester = TreeTester::new(BadParams(values));
        assert_eq!(tester.source.tree.shader_diagnostics().count(), 1);
    }
}

#[test]
fn complete_modules_and_unchanged_static_surfaces_use_the_same_public_path() {
    static MODULE: ShaderAsset = ShaderAsset::module(
        r#"
struct Uniforms { header: vec4<f32>, values: array<vec4<f32>,64> };
@group(0) @binding(0) var<uniform> p: Uniforms;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let vertices=array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4<f32>(vertices[i],0.0,1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return p.values[0]; }
"#,
    );
    struct Static;
    impl TreeView for Static {
        fn show(&mut self, ui: &mut Ui<'_>) {
            shader(&MODULE)
                .width(16.)
                .height(16.)
                .radius(0.)
                .values(&[0., 0., 0., 1., 0.2, 0.4, 0.8, 1.])
                .show(ui)
                .unwrap();
        }
    }
    let mut s = TreeSource::new(Static);
    let mut text = TextContext::new();
    let mut scene = Scene::default();
    s.render_frame(&mut scene, &mut text, (16, 16), 1.).unwrap();
    assert!(
        s.tree.shader_diagnostics().next().is_none(),
        "{:?}",
        s.tree.shader_diagnostics().collect::<Vec<_>>()
    );
    let image = plico_shell::renderer::render_to_image(&scene, 16, 16, s.base_color()).unwrap();
    assert_eq!(image.get_pixel(8, 8).0, [51, 102, 204, 255]);
    assert!(!s.has_anim());
    s.render_frame(&mut scene, &mut text, (16, 16), 1.).unwrap();
    assert_eq!(s.tree.last_layout_runs(), 0);
    assert_eq!(s.tree.last_paint_runs(), 0);
}

#[test]
fn theme_reveal_keeps_old_and_new_shader_uniforms_independent() {
    static SOLID: ShaderAsset =
        ShaderAsset::new("fn plico_effect(_uv:vec2<f32>)->vec4<f32>{return plico.values[0];}");
    #[derive(Default)]
    struct Themed {
        dark: bool,
    }
    impl TreeView for Themed {
        fn theme_transition_duration(&self) -> Duration {
            Duration::from_millis(240)
        }

        fn show(&mut self, ui: &mut Ui<'_>) {
            shader(&SOLID)
                .width(64.)
                .height(64.)
                .radius(0.)
                .values(if self.dark {
                    &[0., 1., 0., 1.]
                } else {
                    &[1., 0., 0., 1.]
                })
                .show(ui)
                .unwrap();
        }
        fn theme(&self) -> plico::Theme {
            if self.dark {
                plico::Theme::dark()
            } else {
                plico::Theme::light()
            }
        }
    }
    fn draw(s: &mut TreeSource<Themed>, text: &mut TextContext) -> Scene {
        let mut scene = Scene::default();
        s.render_frame(&mut scene, text, (64, 64), 1.).unwrap();
        scene
    }
    let clock = plico::VirtualClock::default();
    let mut s = TreeSource::with_clock(Themed::default(), clock.clone());
    let mut text = TextContext::new();
    draw(&mut s, &mut text);
    s.update(|view| view.dark = true);
    draw(&mut s, &mut text);
    clock.advance(Duration::from_millis(100)).unwrap();
    let scene = draw(&mut s, &mut text);
    let image = plico_shell::renderer::render_to_image(&scene, 64, 64, s.base_color()).unwrap();
    assert_eq!(image.get_pixel(32, 32).0, [0, 255, 0, 255]);
    assert_eq!(image.get_pixel(2, 2).0, [255, 0, 0, 255]);
    clock.advance(Duration::from_millis(150)).unwrap();
    let scene = draw(&mut s, &mut text);
    let image = plico_shell::renderer::render_to_image(&scene, 64, 64, s.base_color()).unwrap();
    assert_eq!(image.get_pixel(2, 2).0, [0, 255, 0, 255]);
    assert!(!s.has_anim());
}
