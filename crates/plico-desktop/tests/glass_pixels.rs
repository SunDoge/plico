//! Pixel-level regression tests for the retained Glass page.
use std::{collections::HashSet, time::Duration};

use gallery::{Page, retained_gallery::RetainedGallery};
use kurbo::{Rect, Shape};
use plico::VirtualClock;
use plico_renderer::{FrameSource, PaintCommand, Scene, SemanticRole, TextContext};
use plico_tree::TreeSource;

const VIEWPORT: (f32, f32) = (1120., 820.);

struct Glass {
    source: TreeSource<RetainedGallery>,
    clock: VirtualClock,
    text: TextContext,
    scene: Scene,
    scale: f64,
}

impl Glass {
    fn new(dark: bool, blur: bool, scale: f64) -> Self {
        let mut view = RetainedGallery::default();
        view.shell.navigation.go(Page::Glass);
        view.shell.dark = dark;
        view.set_glass_enabled(blur);
        let clock = VirtualClock::default();
        let mut source = TreeSource::with_clock(view, clock.clone());
        source.set_semantics_enabled(true);
        let mut glass = Self {
            source,
            clock,
            text: TextContext::new(),
            scene: Scene::new(),
            scale,
        };
        glass.frame(0);
        glass
    }

    fn frame(&mut self, ms: u64) {
        self.clock.advance(Duration::from_millis(ms)).unwrap();
        self.source
            .render_logical_frame(&mut self.scene, &mut self.text, VIEWPORT, self.scale)
            .unwrap();
    }

    fn image(&self, scene: &Scene) -> image::RgbaImage {
        plico_shell::renderer::render_to_image(
            scene,
            (f64::from(VIEWPORT.0) * self.scale) as u32,
            (f64::from(VIEWPORT.1) * self.scale) as u32,
            self.source.base_color(),
        )
        .expect("offscreen render")
    }

    fn card_bounds(&self, expected_passes: usize) -> Rect {
        let scene = self.scene.flattened();
        let mut passes = scene.commands.iter().filter_map(|command| {
            if let PaintCommand::Shader { effect, transform } = command
                && effect.reads_backdrop()
            {
                let [width, height] = effect.logical_size();
                Some(transform.transform_rect_bbox(Rect::new(
                    0.,
                    0.,
                    f64::from(width),
                    f64::from(height),
                )))
            } else {
                None
            }
        });
        let card = passes.next().expect("glass pass");
        // The theme reveal paints both endpoints into the same card footprint.
        for _ in 1..expected_passes {
            assert_eq!(passes.next(), Some(card));
        }
        assert!(
            passes.next().is_none(),
            "expected {expected_passes} glass passes"
        );
        card
    }

    fn allowed_regions(&mut self, expected_passes: usize) -> [Rect; 2] {
        let card = self.card_bounds(expected_passes);
        let checkbox = self
            .source
            .semantics()
            .node_by_role(SemanticRole::CheckBox, "Blur background", None)
            .unwrap()
            .bounds;
        let [x0, y0, x1, y1] = checkbox.map(|coord| f64::from(coord) * self.scale);
        [card, Rect::new(x0, y0, x1, y1)].map(|rect| rect.inflate(2., 2.))
    }
}

fn assert_confined(on: &mut Glass, off: &Glass, expected_passes: usize) {
    let regions = on.allowed_regions(expected_passes);
    let actual = on.image(&on.scene);
    let unblurred = off.image(&off.scene);
    assert_eq!(actual.dimensions(), unblurred.dimensions());
    let mut difference_in_card = false;
    for (x, y, actual) in actual.enumerate_pixels() {
        let expected = unblurred.get_pixel(x, y);
        if actual != expected {
            let point = kurbo::Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            assert!(
                regions.iter().any(|rect| rect.contains(point)),
                "blur changed pixel ({x}, {y}) outside {regions:?}"
            );
            difference_in_card |= regions[0].contains(point);
        }
    }
    assert!(difference_in_card, "blur must affect the card");
}

#[test]
fn blur_only_changes_pixels_inside_the_glass_card() {
    for dark in [false, true] {
        let mut on = Glass::new(dark, true, 1.);
        let mut off = Glass::new(dark, false, 1.);
        on.frame(1000);
        off.frame(1000);
        assert_confined(&mut on, &off, 1);
    }
}

#[test]
fn blur_tracks_the_moving_background_across_frames() {
    let mut glass = Glass::new(false, true, 1.);
    let rect = glass.card_bounds(1);
    let probe = (rect.center().x as u32, (rect.y1 - 15.) as u32);
    let mut seen = HashSet::new();
    for _ in 0..12 {
        glass.frame(120);
        seen.insert(glass.image(&glass.scene).get_pixel(probe.0, probe.1).0);
    }
    assert!(
        seen.len() > 4,
        "blurred probe froze while the background moved: {seen:?}"
    );
}

#[test]
fn blur_stays_inside_the_card_at_hidpi() {
    for dark in [false, true] {
        let mut on = Glass::new(dark, true, 2.);
        let mut off = Glass::new(dark, false, 2.);
        on.frame(1000);
        off.frame(1000);
        assert_confined(&mut on, &off, 1);
    }
}

#[test]
fn retained_scene_matches_flattened_render_across_animation_frames() {
    let mut glass = Glass::new(false, true, 1.);
    for step in 0..10 {
        glass.frame(120);
        let retained = glass.image(&glass.scene);
        let flattened = glass.image(&glass.scene.flattened());
        assert!(
            retained == flattened,
            "retained and flat pixels differ at animation frame {step}"
        );
    }
}

#[test]
fn blur_stays_confined_when_theme_changes_during_motion() {
    let mut on = Glass::new(false, true, 1.);
    let mut off = Glass::new(false, false, 1.);
    for glass in [&mut on, &mut off] {
        glass.frame(1000);
        glass.source.update(|view| view.shell.dark = true);
    }
    for _ in 0..3 {
        on.frame(40);
        off.frame(40);
        assert_confined(&mut on, &off, 2);
    }
}

#[test]
fn backdrop_shader_clip_matches_the_glass_card_extent() {
    let mut glass = Glass::new(false, true, 1.);
    glass.frame(1000);
    let card = glass.card_bounds(1);
    let scene = glass.scene.flattened();
    let clip = scene
        .commands
        .windows(2)
        .find_map(|pair| match pair {
            [
                PaintCommand::PushClip { transform, clip },
                PaintCommand::Shader { effect, .. },
            ] if effect.reads_backdrop() => {
                Some(transform.transform_rect_bbox(clip.bounding_box()))
            }
            _ => None,
        })
        .expect("backdrop shader must be clipped");
    assert!(clip.width() < 400. && clip.height() < 300., "{clip:?}");
    assert!((clip.x0 - card.x0).abs() <= 1.);
    assert!((clip.y0 - card.y0).abs() <= 1.);
    assert!((clip.x1 - card.x1).abs() <= 1.);
    assert!((clip.y1 - card.y1).abs() <= 1.);
}
