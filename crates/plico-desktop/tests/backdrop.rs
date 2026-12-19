use plico::materials::BackdropBlur;
use plico_renderer::testing::draw_frame;
use plico_renderer::{FrameSource, PaintCommand, Scene, TextContext};
use plico_tree::prelude::*;
struct Demo {
    blur: f32,
    shift: f32,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column()
            .size(200., 140.)
            .background(Color::Literal(0xee2222))
            .show(ui, |ui| {
                box_()
                    .absolute(100. + self.shift, 0.)
                    .size(100., 140.)
                    .background(Color::Literal(0x2244ee))
                    .show(ui);
                backdrop_blur(BackdropBlur {
                    radius: self.blur,
                    ..Default::default()
                })
                .absolute(40., 20.)
                .size(120., 100.)
                .radius(20.)
                .show(ui)
                .unwrap();
                box_()
                    .absolute(96., 60.)
                    .size(8., 8.)
                    .background(Color::Literal(0x00ee00))
                    .show(ui);
            });
    }
}

fn scene(source: &mut TreeSource<Demo>, tcx: &mut TextContext, scale: f64) -> Scene {
    let mut scene = Scene::new();
    draw_frame(source, &mut scene, tcx, (200, 140), scale);
    scene
}

#[test]
fn blur_filters_only_prior_pixels_and_respects_panel_clip_at_two_scales() {
    for scale in [1., 2.] {
        let mut source = TreeSource::new(Demo {
            blur: 10.,
            shift: 0.,
        });
        let mut tcx = TextContext::new();
        let blurred = scene(&mut source, &mut tcx, scale);
        assert!(blurred.flattened().commands.iter().any(|command| {
            matches!(command, PaintCommand::Shader { effect, .. } if effect.reads_backdrop())
        }));
        source.update(|view| view.blur = 0.);
        let sharp = scene(&mut source, &mut tcx, scale);
        assert_eq!(source.tree.last_layout_runs(), 0);
        let w = (200. * scale) as u32;
        let h = (140. * scale) as u32;
        let blurred =
            plico_shell::renderer::render_to_image(&blurred, w, h, source.base_color()).unwrap();
        let sharp =
            plico_shell::renderer::render_to_image(&sharp, w, h, source.base_color()).unwrap();
        let pixel = |x: f64, y: f64| ((x * scale) as u32, (y * scale) as u32);
        assert_eq!(
            blurred.get_pixel(pixel(95., 10.).0, pixel(95., 10.).1).0,
            sharp.get_pixel(pixel(95., 10.).0, pixel(95., 10.).1).0,
            "outside panel must stay sharp"
        );
        assert_eq!(
            blurred.get_pixel(pixel(41., 21.).0, pixel(41., 21.).1).0,
            sharp.get_pixel(pixel(41., 21.).0, pixel(41., 21.).1).0,
            "rounded corner must not filter"
        );
        let inside = blurred.get_pixel(pixel(95., 45.).0, pixel(95., 45.).1).0;
        let original = sharp.get_pixel(pixel(95., 45.).0, pixel(95., 45.).1).0;
        assert!(
            inside[2] > original[2] + 15,
            "expected actual red/blue mixing: {inside:?} vs {original:?}"
        );
        assert_eq!(
            blurred.get_pixel(pixel(99., 63.).0, pixel(99., 63.).1).0,
            sharp.get_pixel(pixel(99., 63.).0, pixel(99., 63.).1).0,
            "foreground must stay sharp"
        );
    }
}
#[test]
fn idle_scene_is_reused_and_moving_background_invalidates_it() {
    let mut source = TreeSource::new(Demo {
        blur: 10.,
        shift: 0.,
    });
    let mut tcx = TextContext::new();
    let a = scene(&mut source, &mut tcx, 1.);
    let b = scene(&mut source, &mut tcx, 1.);
    let fragment = |scene: &Scene| {
        scene
            .commands
            .iter()
            .find_map(|command| match command {
                PaintCommand::Fragment { scene, .. } => Some(scene.commands.as_ptr()),
                _ => None,
            })
            .expect("retained root fragment")
    };
    assert_eq!(fragment(&a), fragment(&b));
    assert_eq!(source.tree.last_paint_runs(), 0);
    source.update(|view| view.shift = 20.);
    let c = scene(&mut source, &mut tcx, 1.);
    assert_ne!(fragment(&b), fragment(&c));
    let a = plico_shell::renderer::render_to_image(&b, 200, 140, source.base_color()).unwrap();
    let c = plico_shell::renderer::render_to_image(&c, 200, 140, source.base_color()).unwrap();
    assert_ne!(a.get_pixel(105, 45), c.get_pixel(105, 45));
}
