#![cfg(all(feature = "wgpu", not(target_arch = "wasm32")))]

use plico_renderer::{
    FrameSource, Modifiers, Point, PointerEvent, PointerPhase, Scene, TextContext, UiEvent,
};
use plico_tree::prelude::*;

fn scene_at(view: impl TreeView, width: u32, height: u32, scale: f64) -> Scene {
    let mut scene = Scene::new();
    TreeSource::with_clock(view, plico::VirtualClock::default())
        .render_frame(&mut scene, &mut TextContext::new(), (width, height), scale)
        .unwrap();
    scene
}

struct Scrollport;

impl TreeView for Scrollport {
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().size(100., 100.).show(ui, |ui| {
            box_()
                .size(100., 1000.)
                .shrink(0.)
                .background(Color::Literal(0x000000))
                .show(ui);
        });
    }
}

#[test]
fn overlay_scrollbar_pixels_scale_once_at_one_and_two_x() {
    let mut thumb_colors = Vec::new();
    for scale in [1, 2] {
        let mut source = TreeSource::with_clock(Scrollport, plico::VirtualClock::default());
        let mut scene = Scene::new();
        let mut text = TextContext::new();
        source
            .render_frame(&mut scene, &mut text, (100, 100), f64::from(scale))
            .unwrap();
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Move,
            position: Point { x: 93., y: 16. },
            button: None,
            buttons: 0,
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }));
        source
            .render_frame(&mut scene, &mut text, (100, 100), f64::from(scale))
            .unwrap();
        let size = 100 * scale;
        let image =
            plico_shell::renderer::render_to_image(&scene, size, size, peniko::Color::BLACK)
                .expect("offscreen scrollbar render");
        let thumb = image.get_pixel(93 * scale, 16 * scale).0;
        assert!(
            thumb[..3].iter().any(|channel| *channel > 30),
            "thumb pixel: {thumb:?}"
        );
        assert_eq!(image.get_pixel(50 * scale, 50 * scale).0[..3], [0, 0, 0]);
        thumb_colors.push(thumb);
    }
    assert_eq!(thumb_colors[0], thumb_colors[1]);
}

struct Options;

impl TreeView for Options {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().show(ui, |ui| {
            column()
                .absolute(5., 5.)
                .size(90., 90.)
                .padding(5.)
                .clip(true)
                .show(ui, |ui| {
                    for index in 0..4 {
                        let background = if index == 1 {
                            Color::Literal(0x334155)
                        } else {
                            Color::Literal(0)
                        };
                        row()
                            .key(index)
                            .size(80., 20.)
                            .shrink(0.)
                            .padding_left(5.)
                            .background(background)
                            .show(ui, |ui| {
                                text("option").color(Color::Literal(0xffffff)).show(ui);
                            });
                    }
                });
        });
    }
}

#[test]
fn cached_text_fragment_does_not_corrupt_the_following_fill() {
    let scene = scene_at(Options, 100, 100, 1.);
    let image = plico_shell::renderer::render_to_image(&scene, 100, 100, peniko::Color::BLACK)
        .expect("offscreen options render");
    // Sample the second option outside its text. Direct outline rendering
    // legitimately covers the old (20, 35) sample with the letter `o`.
    assert_eq!(image.get_pixel(80, 35).0, [51, 65, 85, 255]);
}

struct Conversation;

impl TreeView for Conversation {
    fn show(&mut self, ui: &mut Ui<'_>) {
        each(0..2_000)
            .item_height(24.)
            .height(100.)
            .show(ui, |ui, index| {
                let label = if index == 0 {
                    "visible"
                } else {
                    "a long retained conversation line that is outside the viewport"
                };
                text(label).show(ui);
            });
    }
}

#[test]
fn offscreen_text_nodes_do_not_grow_the_encoded_frame() {
    let scene = scene_at(Conversation, 400, 100, 1.);
    let count = scene.flattened().commands.len();
    assert!(
        count < 16,
        "offscreen retained text expanded to {count} frame commands"
    );
}
