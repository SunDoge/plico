use plico::{Clock, FrameTime};
use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Timed {
    seen: Vec<FrameTime>,
    count: u32,
}
impl TreeView for Timed {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.seen.push(ui.time());
        let elapsed = ui.now().as_millis();
        text(format!("Time: {elapsed}")).show(ui);
        button("Increment").on_click(|| self.count += 1).show(ui);
        ui.request_animation_frame_if(ui.now() < Duration::from_millis(200));
    }
}
#[test]
fn injected_clock_drives_ui_pause_and_future_frames_without_sleep() {
    let clock = VirtualClock::default();
    let mut s = TreeSource::with_clock(Timed::default(), clock.clone());
    let mut text = TextContext::new();
    s.set_semantics_enabled(true);
    s.prepare_layout(&mut text, 600, 300).unwrap();
    assert_eq!(s.view().seen[0], FrameTime::default());
    assert!(s.has_anim());
    clock.advance(Duration::from_millis(100)).unwrap();
    s.prepare_layout(&mut text, 600, 300).unwrap();
    assert_eq!(
        s.view().seen.last().unwrap().delta,
        Duration::from_millis(100)
    );
    assert!(
        s.semantics()
            .nodes
            .iter()
            .any(|n| n.label.as_deref() == Some("Time: 100"))
    );
    s.request_rebuild();
    s.prepare_layout(&mut text, 600, 300).unwrap();
    assert_eq!(s.view().seen.last().unwrap().delta, Duration::ZERO);
    let id = s
        .semantics()
        .expect_node(SemanticRole::Button, "Increment")
        .id;
    let before = s.view().seen.len();
    assert!(s.handle_semantic_action(SemanticAction::Click { target: id }));
    s.prepare_layout(&mut text, 600, 300).unwrap();
    assert_eq!(s.view().count, 1);
    let rebuilt = &s.view().seen[before..];
    assert!(rebuilt.len() >= 2);
    assert!(rebuilt.iter().all(|time| *time == rebuilt[0]));
    clock.advance(Duration::from_millis(100)).unwrap();
    s.prepare_layout(&mut text, 600, 300).unwrap();
    assert!(!s.has_anim());
}
#[test]
fn injected_clock_drives_host_layout_tweens_too() {
    #[derive(Default)]
    struct BoxView {
        expanded: bool,
        node: Option<NodeId>,
    }
    impl TreeView for BoxView {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let width = ui.animate_to(if self.expanded { 300. } else { 100. },
                Animation::tween(Duration::from_millis(200), Easing::Linear));
            self.node = Some(
                column().align(Align::Start).show(ui, |ui| column().width(width).show_id(ui, |_| {}).0).inner);
        }
    }
    let mut tester = TreeTester::new(BoxView::default());
    let node = tester.view().node.unwrap();
    tester.update(|view| view.expanded = true);
    tester.advance(Duration::from_millis(100));
    assert_eq!(tester.source.tree.rect_of(node).unwrap().width(), 200.);
    tester.advance(Duration::from_millis(100));
    assert_eq!(tester.source.tree.rect_of(node).unwrap().width(), 300.);
    assert!(!tester.source.has_anim());
}
#[test]
fn external_clock_trait_does_not_require_instant() {
    struct GameClock;
    impl Clock for GameClock {
        fn now(&self) -> Duration {
            Duration::from_secs(3)
        }
    }
    let mut s = TreeSource::with_clock(Timed::default(), GameClock);
    let mut text = TextContext::new();
    s.prepare_layout(&mut text, 600, 300).unwrap();
    assert_eq!(s.view().seen[0].now, Duration::from_secs(3));
    assert_eq!(s.view().seen[0].delta, Duration::ZERO);
    assert!(!s.has_anim());
}

#[test]
fn native_windows_schedule_animation_and_match_the_background() {
    use plico_desktop::{WindowBackground, WindowOptions};

    let mut text = TextContext::new();
    let animated = || TestView(|ui| ui.request_animation_frame());
    for background in [
        WindowBackground::Opaque,
        WindowBackground::Transparent,
        WindowBackground::Blurred,
    ] {
        let options = WindowOptions::new().background(background);
        let mut source = TreeSource::for_window(animated(), &options);
        source.prepare_layout(&mut text, 100, 100).unwrap();
        assert!(source.has_anim());
        assert_eq!(
            source.base_color().components[3] == 0.,
            background.requires_alpha()
        );
    }
    let mut capture = TreeSource::new(animated());
    capture.prepare_layout(&mut text, 100, 100).unwrap();
    assert!(!capture.has_anim());
}
