use plico::VirtualClock;
use plico_renderer::{FrameSource, PaintCommand, Scene, TextContext};
use plico_tree::prelude::*;
use plico_wgpu::Renderer;
use std::time::Duration;

struct Panel {
    x: f32,
    opacity: f32,
    shows: usize,
}

impl TreeView for Panel {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column().align(Align::Start).show(ui, |ui| {
            column()
                .size(72., 52.)
                .clip(true)
                .align(Align::Start)
                .show(ui, |ui| {
                    column()
                        .size(52., 44.)
                        .radius(10.)
                        .opacity(self.opacity)
                        .translate(self.x, 0.)
                        .background(Color::Accent)
                        .show_animated(
                            ui,
                            Animation::tween(Duration::from_millis(200), Easing::Linear),
                            |ui| {
                                box_()
                                    .size(30., 26.)
                                    .radius(6.)
                                    .background(Color::Panel)
                                    .show(ui);
                                // The second child extends beyond the animated group's layout box.
                                box_()
                                    .absolute(48., 4.)
                                    .size(16., 12.)
                                    .background(Color::Panel)
                                    .show(ui);
                            },
                        );
                });
        });
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn retained_style_presentation_matches_fresh_pixels() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(
        Panel {
            x: 0.,
            opacity: 1.,
            shows: 0,
        },
        clock.clone(),
    );
    let mut text = TextContext::new();
    let mut render = |source: &mut TreeSource<Panel>| {
        let mut scene = Scene::new();
        source
            .render_frame(&mut scene, &mut text, (96, 64), 1.5)
            .unwrap();
        let opacity = scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| match command {
                PaintCommand::PushLayer {
                    alpha, clip: None, ..
                } => Some(*alpha),
                _ => None,
            });
        let pixels = renderer
            .render_scene(&scene, [144, 96], [0.; 4], false)
            .unwrap();
        (pixels, opacity)
    };
    let (rest, resting_alpha) = render(&mut source);
    assert_eq!(resting_alpha, None);
    let pixel = |x: usize, y: usize| {
        let offset: usize = (y * 144 + x) * 4;
        &rest[offset..offset + 4]
    };
    assert_ne!(pixel(85, 14), pixel(85, 40), "overflowing child is visible");
    source.update(|panel| {
        panel.x = 25.;
        panel.opacity = 0.5;
    });
    render(&mut source);
    let shows = source.view().shows;
    for (ms, x, opacity) in [(100, 12.5, 0.75), (200, 25., 0.5)] {
        clock.set(Duration::from_millis(ms)).unwrap();
        let (actual, rendered_alpha) = render(&mut source);
        assert_eq!(rendered_alpha, Some(opacity));
        let (fresh, _) = render(&mut TreeSource::with_clock(
            Panel {
                x,
                opacity,
                shows: 0,
            },
            clock.clone(),
        ));
        assert_ne!(actual, rest, "{ms} ms");
        assert_eq!(actual, fresh, "{ms} ms");
        assert_eq!(source.view().shows, shows);
        assert_eq!(source.tree.last_layout_runs(), 0);
    }
    source.update(|panel| {
        panel.x = 0.;
        panel.opacity = 1.;
    });
    render(&mut source);
    clock.set(Duration::from_millis(400)).unwrap();
    assert_eq!(render(&mut source), (rest, None));
    assert!(!source.has_anim());
}
