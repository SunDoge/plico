use plico::{VirtualClock, prelude::*};
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_runtime::{HostView, Source};
use plico_wgpu::Renderer;
use std::time::Duration;

struct Panel {
    x: f32,
    opacity: f32,
}

impl HostView for Panel {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).width(72.).height(52.).clip(true).children(|cx| {
            column(cx)
                .width(52.)
                .height(44.)
                .radius(10.)
                .opacity(self.opacity)
                .translate(self.x, 0.)
                .background(Color::Accent)
                .transition(200)
                .children(|cx| {
                    column(cx)
                        .width(30.)
                        .height(26.)
                        .radius(6.)
                        .background(Color::Panel)
                        .children(|_| {});
                });
        });
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn retained_style_presentation_matches_fresh_pixels() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(Panel { x: 0., opacity: 1. }, clock.clone());
    let mut text = TextContext::new();
    let mut render = |source: &mut Source<Panel>| {
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (96, 64), 1.5)
            .unwrap();
        renderer
            .render_scene(&scene, [144, 96], [0.; 4], false)
            .unwrap()
    };
    let rest = render(&mut source);
    source.update(|panel| {
        *panel = Panel {
            x: 25.,
            opacity: 0.5,
        }
    });
    render(&mut source);
    for (ms, x, opacity) in [(100, 12.5, 0.75), (200, 25., 0.5)] {
        clock.set(Duration::from_millis(ms)).unwrap();
        let actual = render(&mut source);
        let fresh = render(&mut Source::with_clock(Panel { x, opacity }, clock.clone()));
        assert_ne!(actual, rest, "{ms} ms");
        assert_eq!(actual, fresh, "{ms} ms");
        assert_eq!(source.frame_diagnostics().backend.sync_visits, 0);
    }
    source.update(|panel| *panel = Panel { x: 0., opacity: 1. });
    render(&mut source);
    clock.set(Duration::from_millis(400)).unwrap();
    assert_eq!(render(&mut source), rest);
    assert!(!source.has_anim());
}
