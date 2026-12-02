use plico::VirtualClock;
use plico::prelude::*;
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, Scene, TextContext, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use plico_runtime::{HostView, Source};
use std::time::Duration;

struct Demo {
    display: Display,
    opacity: f32,
    offset: f32,
    declarations: usize,
}
impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        self.declarations += 1;
        scroll(cx).width(120.).height(80.).children(|cx| {
            column(cx).height(120.).shrink(0.).children(|_| {});
            column(cx)
                .display(self.display)
                .opacity(self.opacity)
                .translate(self.offset, 0.)
                .shrink(0.)
                .children(|cx| {
                    loading_indicator(cx, LoadingKind::Morph, "Busy", LoadingOptions::default());
                });
            column(cx).height(120.).shrink(0.).children(|_| {});
        });
    }
}

struct Host {
    source: Source<Demo>,
    clock: VirtualClock,
    text: TextContext,
    scene: Scene,
}
impl Host {
    fn new() -> Self {
        let clock = VirtualClock::default();
        Self {
            source: Source::with_clock(
                Demo {
                    display: Display::Flex,
                    opacity: 1.,
                    offset: 0.,
                    declarations: 0,
                },
                clock.clone(),
            ),
            clock,
            text: TextContext::new(),
            scene: Scene::new(),
        }
    }
    fn render(&mut self) {
        self.clock.advance(Duration::from_millis(17)).unwrap();
        self.source
            .render_frame(&mut self.scene, &mut self.text, (240, 240), 1.)
            .unwrap();
    }
    fn settle(&mut self) {
        // Include the scroll thumb's independent fade.
        for _ in 0..4 {
            self.clock.advance(Duration::from_secs(2)).unwrap();
            self.render();
        }
    }
    fn wheel(&mut self, dy: f64) {
        self.source.handle_event(UiEvent::Wheel(WheelEvent {
            position: Point { x: 20., y: 20. },
            delta_x: 0.,
            delta_y: dy,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::default(),
        }));
        self.settle();
    }
}

#[test]
fn clipped_loading_sleeps_and_scroll_wakes_it_without_application_input() {
    let mut host = Host::new();
    host.settle();
    assert!(!host.source.has_anim(), "initially below the scrollport");
    let count = host.source.view().declarations;
    host.render();
    assert_eq!(
        count,
        host.source.view().declarations,
        "idle render should reuse declarations"
    );
    host.wheel(50.);
    assert!(
        host.source.has_anim(),
        "partially visible after scrolling into the clip"
    );
    host.wheel(-50.);
    assert!(!host.source.has_anim(), "hidden after scrolling back");
}

#[test]
fn hidden_ancestor_and_occluded_window_release_and_reacquire_the_animation() {
    let mut host = Host::new();
    host.settle();
    host.wheel(100.);
    assert!(host.source.has_anim());
    host.source.update(|v| v.display = Display::None);
    host.settle();
    assert!(!host.source.has_anim(), "display none");
    host.source.update(|v| v.display = Display::Flex);
    host.settle();
    assert!(host.source.has_anim(), "display restored");
    host.source.update(|v| v.opacity = 0.);
    host.settle();
    assert!(!host.source.has_anim(), "transparent ancestor");
    host.source.update(|v| v.opacity = 1.);
    host.settle();
    assert!(host.source.has_anim(), "opacity restored");
    host.source.update(|v| v.offset = 300.);
    host.settle();
    assert!(!host.source.has_anim(), "translated outside window");
    host.source.update(|v| v.offset = 0.);
    host.settle();
    assert!(host.source.has_anim(), "translation restored");
    host.source.set_window_occluded(true);
    host.settle();
    assert!(!host.source.has_anim(), "occluded window");
    host.source.set_window_occluded(false);
    host.settle();
    assert!(host.source.has_anim(), "window restored");
}

#[test]
fn a_visibility_only_observer_wakes_once_per_window_edge_crossing() {
    struct Observer {
        x: f32,
        observations: Vec<bool>,
    }
    impl HostView for Observer {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .absolute(self.x, 0.)
                .width(40.)
                .height(20.)
                .children(|cx| {
                    self.observations.push(cx.presentation_visible());
                });
        }
    }
    let mut source = Source::new(Observer {
        x: 260.,
        observations: Vec::new(),
    });
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    let mut settle = |s: &mut Source<Observer>| {
        for _ in 0..4 {
            s.render_frame(&mut scene, &mut text, (240, 100), 1.)
                .unwrap();
        }
        assert!(!s.has_anim());
    };
    settle(&mut source);
    assert_eq!(source.view().observations.last(), Some(&false));
    source.update(|v| v.x = 230.);
    settle(&mut source);
    assert_eq!(source.view().observations.last(), Some(&true));
    let count = source.view().observations.len();
    source.update(|v| v.x = 225.);
    settle(&mut source);
    // A motion *inside* the visible slice changes the bounds without
    // scheduling an additional geometry-feedback declaration.
    assert_eq!(source.view().observations.len(), count + 1);
    source.update(|v| v.x = -41.);
    settle(&mut source);
    assert_eq!(source.view().observations.last(), Some(&false));
}

#[test]
fn visibility_margin_respects_fixed_clips_and_transformed_area() {
    #[derive(Default)]
    struct Observer {
        clip: bool,
        samples: Vec<[bool; 3]>,
    }
    impl HostView for Observer {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            column(cx)
                .width(100.)
                .height(80.)
                .clip(self.clip)
                .children(|cx| {
                    column(cx)
                        .absolute(80., 0.)
                        .width(40.)
                        .height(20.)
                        .scale(2., 1.)
                        .children(|cx| {
                            self.samples.push([
                                cx.in_view(0.5, [0.; 4]),
                                cx.in_view(0.6, [0., 20., 0., 0.]),
                                cx.in_view(0.5, [0., -10., 0., 0.]),
                            ]);
                        });
                });
            text(cx, "Unrelated sibling");
        }
    }
    let mut source = Source::new(Observer {
        clip: true,
        ..Default::default()
    });
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut settle = |s: &mut Source<Observer>| {
        let mut visits = 0;
        for _ in 0..3 {
            s.render_frame(&mut scene, &mut text, (100, 100), 1.)
                .unwrap();
            let mut stats = plico_renderer::FrameStats::default();
            s.augment_frame_stats(&mut stats);
            visits += stats.flatten_visits;
        }
        (*s.view().samples.last().unwrap(), visits)
    };
    assert_eq!(settle(&mut source).0, [true, false, false]);
    source.update(|view| view.clip = false);
    assert_eq!(settle(&mut source), ([true, true, false], 2));
    source.set_window_occluded(true);
    assert_eq!(settle(&mut source).0, [false; 3]);
}
