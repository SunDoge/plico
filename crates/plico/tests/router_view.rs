use std::time::Duration;

use plico::prelude::*;
use plico::{Easing, Engine, FrameTime};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Home,
    Settings,
}

struct TestApp {
    router: Router<Page>,
    calls: [usize; 2],
    local_initializations: usize,
}

impl Default for TestApp {
    fn default() -> Self {
        let mut router = Router::new(Page::Home);
        router.transition = RouterTransition::Slide;
        Self {
            router,
            calls: [0; 2],
            local_initializations: 0,
        }
    }
}

impl TestApp {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        // `view` returns an owned snapshot: this closure can borrow the rest of
        // `self` without fighting a live mutable borrow of `self.router`.
        self.router.view().show(cx, |cx, page| {
            let index = usize::from(page == Page::Settings);
            self.calls[index] += 1;
            let local = cx.state(|| {
                self.local_initializations += 1;
                7_u32
            });
            column(cx).key("content").children(|cx| {
                text(
                    cx,
                    if page == Page::Home {
                        "Home"
                    } else {
                        "Settings"
                    },
                );
                text(cx, local.read().to_string());
            });
        });
    }
}

fn frame(engine: &mut Engine, app: &mut TestApp, now: u64) {
    engine.set_time(FrameTime {
        now: Duration::from_millis(now),
        delta: Duration::from_millis(16),
    });
    engine.frame_declarations(|cx| app.show(cx)).unwrap();
}

#[test]
fn page_host_builds_both_pages_only_during_the_transition() {
    let mut engine = Engine::default();
    let mut app = TestApp::default();
    frame(&mut engine, &mut app, 0);
    assert_eq!(app.calls, [1, 0]);
    assert_eq!(app.local_initializations, 1);

    app.router.go(Page::Settings);
    frame(&mut engine, &mut app, 16);
    assert_eq!(
        app.calls,
        [2, 1],
        "the inert leaving page and new page build together"
    );
    assert_eq!(app.local_initializations, 2);

    frame(&mut engine, &mut app, 300);
    assert_eq!(
        app.calls,
        [2, 2],
        "a hidden history page is retained without rebuilding"
    );

    app.router.back();
    frame(&mut engine, &mut app, 316);
    assert_eq!(app.calls, [3, 3]);
    assert_eq!(
        app.local_initializations, 2,
        "Back remounts neither page-local state slot"
    );
}

#[test]
fn reduced_motion_replaces_the_page_atomically() {
    let mut engine = Engine::default();
    engine.set_display_preferences(plico::DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    let mut app = TestApp::default();
    frame(&mut engine, &mut app, 0);
    app.router.go(Page::Settings);
    frame(&mut engine, &mut app, 16);
    assert_eq!(
        app.calls,
        [1, 1],
        "the old page is retained but not rebuilt"
    );
}

#[test]
fn slide_layers_mirror_in_rtl_and_share_the_nearest_visible_backdrop() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut router = Router::new(false);
        router.transition = RouterTransition::Slide;
        router.animation = Some(Animation::tween(Duration::from_millis(200), Easing::Linear));
        let mut engine = Engine::default();
        engine.set_viewport(400., 300.).unwrap();
        let render = |engine: &mut Engine, router: &mut Router<bool>, now| {
            engine.set_time(FrameTime {
                now: Duration::from_millis(now),
                delta: Duration::from_millis(16),
            });
            engine
                .frame_declarations(|cx| {
                    column(cx)
                        .direction(direction)
                        .background(Color::Panel)
                        .background_alpha(0.8)
                        .children(|cx| {
                            column(cx)
                                .background(Color::rgba(0, 0, 0, 0))
                                .children(|cx| {
                                    router.view().show(cx, |cx, page| {
                                        text(cx, if page { "Second" } else { "First" });
                                    });
                                });
                        });
                })
                .unwrap();
        };
        render(&mut engine, &mut router, 0);
        router.go(true);
        render(&mut engine, &mut router, 16);
        render(&mut engine, &mut router, 100);
        let mut host = engine.root();
        for _ in 0..3 {
            host = engine.node(host).unwrap().children[0];
        }
        let &[lower, upper] = engine.node(host).unwrap().children else {
            panic!("expected two page layers")
        };
        let sign = if direction == Direction::Ltr { 1. } else { -1. };
        for back in [false, true] {
            if back {
                render(&mut engine, &mut router, 300);
                router.back();
                render(&mut engine, &mut router, 316);
                render(&mut engine, &mut router, 400);
            }
            let lower_node = engine.node(lower).unwrap();
            let upper_node = engine.node(upper).unwrap();
            let top_x = upper_node.style.translate[0] * sign;
            let lower_x = lower_node.style.translate[0] * sign;
            let expected = if back { 168. } else { 232. };
            assert!(
                (top_x - expected).abs() < 0.001,
                "upper layer at {top_x} instead of {expected}"
            );
            assert!((lower_x + (400. - top_x) * 0.3).abs() < 0.001);
            assert!(upper_node.style.shadow.is_some());
            assert!(lower_node.style.shadow.is_none());
            let host = engine.node(engine.parent(upper).unwrap()).unwrap();
            assert_eq!(host.children, &[lower, upper]);
            for page in [lower_node, upper_node] {
                assert_eq!(page.style.background, Some(Color::Panel));
                assert_eq!(page.style.background_alpha, 0.8);
            }
            let dim = engine
                .node(*engine.node(lower).unwrap().children.last().unwrap())
                .unwrap();
            assert!((dim.style.background_alpha - (1. - top_x / 400.) * 0.06).abs() < 0.001);
        }
        render(&mut engine, &mut router, 600);
        assert!(engine.node(lower).unwrap().style.background.is_none());
    }
}

#[test]
fn fade_builds_only_the_destination_and_preserves_history_state() {
    let mut engine = Engine::default();
    let mut app = TestApp::default();
    app.router.transition = RouterTransition::Fade;
    frame(&mut engine, &mut app, 0);
    app.router.go(Page::Settings);
    frame(&mut engine, &mut app, 16);
    frame(&mut engine, &mut app, 90);
    assert_eq!(app.calls, [1, 2]);
    frame(&mut engine, &mut app, 200);
    app.router.back();
    frame(&mut engine, &mut app, 216);
    assert_eq!(app.calls, [2, 3]);
    assert_eq!(app.local_initializations, 2);
}

#[test]
fn unbuilt_history_entries_do_not_evict_a_mounted_editor() {
    let mut router = Router::new(0usize);
    router.transition = RouterTransition::None;
    let mut engine = Engine::default();
    let mut mounts = [0; 16];
    let mut render = |router: &mut Router<usize>| {
        engine
            .frame_declarations(|cx| {
                router.view().show(cx, |cx, page| {
                    let draft = cx
                        .state(|| {
                            mounts[page] += 1;
                            TextBuffer::new()
                        })
                        .get();
                    text_input(cx, "Notes", &draft).response();
                });
            })
            .unwrap();
    };
    render(&mut router);
    for route in 1..=15 {
        router.go(route);
    }
    render(&mut router);
    router.go_by(-15);
    render(&mut router);
    assert_eq!(mounts[0], 1);
    assert_eq!(mounts[15], 1);
    assert_eq!(mounts[1..15], [0; 14]);
}
