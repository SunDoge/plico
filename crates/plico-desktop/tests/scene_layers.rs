use plico::prelude::*;
use plico_desktop::{HostView, Source};
use plico_renderer::{FrameSource, Scene, TextContext};

struct Layers {
    changed: bool,
}
impl HostView for Layers {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).width(300).height(200).clip(true).opacity(0.8) + |cx| {
            row(cx).width(200).height(60).clip(true).opacity(0.7)
                .background(if self.changed { Color::Accent } else { Color::Panel }) + |cx|
            {
                text(cx, "Nested text");
            };
            text(cx, "Sibling inside outer clip");
        };
        text(cx, "Outside both clips");
    }
}

#[test]
fn scene_rebuilds_preserve_nested_layers_and_siblings() {
    let mut source = Source::with_clock(Layers { changed: false }, plico::VirtualClock::default());
    let mut text = TextContext::new();
    let mut rebuilt = Scene::new();
    source
        .render_frame(&mut rebuilt, &mut text, (480, 360), 1.)
        .unwrap();
    for (index, scale) in [1., 2., 2., 1.].into_iter().enumerate() {
        source.update(|view| view.changed = !view.changed);
        source
            .render_frame(&mut rebuilt, &mut text, (480, 360), scale)
            .unwrap();
        if matches!(index, 1 | 3) {
            assert_eq!(
                source.frame_diagnostics().backend.scene_builds,
                1,
                "DPI changed"
            );
        }
        let nodes = source.build_frame(&mut text, 480, 360);
        let mut reference = Scene::new();
        plico_renderer::scene::build_scene_scaled_layers(
            &mut reference,
            &[&nodes],
            &mut text,
            480,
            360,
            source.base_color(),
            scale,
        );
        assert_eq!(rebuilt.commands.as_slice(), reference.commands.as_slice());
        let actual =
            plico_shell::renderer::render_to_image(&rebuilt, 480, 360, source.base_color())
                .unwrap();
        let expected =
            plico_shell::renderer::render_to_image(&reference, 480, 360, source.base_color())
                .unwrap();
        assert_eq!(actual.as_raw(), expected.as_raw());
    }
}

#[test]
fn unchanged_backdrop_is_reencoded_when_its_prefix_changes() {
    struct Backdrop(bool);
    impl HostView for Backdrop {
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(80)
                .height(40)
                .background(if self.0 { Color::Accent } else { Color::Panel })
                .children(|_| {});
            column(cx)
                .width(80)
                .height(40)
                .backdrop_blur(8.)
                .children(|cx| {
                    text(cx, "Glass");
                });
        }
    }
    let mut source = Source::with_clock(Backdrop(false), plico::VirtualClock::default());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, &mut text, (200, 200), 1.)
        .unwrap();
    source.update(|view| view.0 = true);
    source
        .render_frame(&mut scene, &mut text, (200, 200), 1.)
        .unwrap();
    assert_eq!(source.frame_diagnostics().backend.scene_builds, 1);
    let nodes = source.build_frame(&mut text, 200, 200);
    let mut full = Scene::new();
    plico_renderer::scene::build_scene_scaled_layers(
        &mut full,
        &[&nodes],
        &mut text,
        200,
        200,
        source.base_color(),
        1.,
    );
    assert_eq!(scene.commands.as_slice(), full.commands.as_slice());
}
