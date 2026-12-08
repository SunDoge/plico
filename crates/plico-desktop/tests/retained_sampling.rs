use std::time::Duration;

use plico::VirtualClock;
use plico_renderer::{FrameSource, PaintCommand, Scene, SemanticAction, SemanticRole, TextContext};
use plico_tree::prelude::*;

#[derive(Default)]
struct Demo {
    calls: usize,
    count: usize,
    incoming: Option<usize>,
    dark: bool,
    logical_animation: bool,
    fade: bool,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().align(Align::Start).show(ui, |ui| {
            column()
                .opacity(if self.fade { 0.2 } else { 1. })
                .show_animated(
                    ui,
                    Animation::tween(Duration::from_millis(200), Easing::Linear),
                    |ui| {
                        text_fmt(format_args!("Count {}", self.count)).show(ui);
                    },
                );
            if button("Increment").show(ui).clicked() {
                self.count += 1;
                ui.request_rebuild();
            }
        });
        if self.logical_animation && ui.now() < Duration::from_millis(100) {
            ui.request_animation_frame();
        }
    }

    fn theme(&self) -> Theme {
        if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        }
    }

    fn poll_updates(&mut self) -> bool {
        if let Some(value) = self.incoming.take() {
            self.count = value;
            true
        } else {
            false
        }
    }
}

fn source(clock: &VirtualClock) -> TreeSource<Demo> {
    let mut source = TreeSource::with_clock(Demo::default(), clock.clone());
    source.set_semantics_enabled(true);
    source
}

fn sample(
    source: &mut TreeSource<Demo>,
    text: &mut TextContext,
    size: (u32, u32),
    scale: f64,
) -> Scene {
    let mut scene = Scene::new();
    source.render_frame(&mut scene, text, size, scale).unwrap();
    scene
}

fn root_fragment(scene: &Scene) -> &Scene {
    scene
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Fragment { scene, .. } => Some(scene),
            _ => None,
        })
        .unwrap()
}

fn count_label(source: &mut TreeSource<Demo>, value: usize) -> [f32; 4] {
    let label = format!("Count {value}");
    source
        .semantics()
        .node_by_role(SemanticRole::Label, &label, None)
        .unwrap()
        .bounds
}

#[test]
fn native_idle_and_layout_samples_share_the_retained_tree() {
    let clock = VirtualClock::default();
    let mut source = source(&clock);
    let mut text = TextContext::new();
    let initial = sample(&mut source, &mut text, (400, 300), 1.);
    let fragment = root_fragment(&initial).commands.as_ptr();
    let calls = source.view().calls;
    for _ in 0..120 {
        clock.advance(Duration::from_millis(16)).unwrap();
        let scene = sample(&mut source, &mut text, (400, 300), 1.);
        assert_eq!(source.tree.last_layout_runs(), 0);
        assert_eq!(source.tree.last_paint_runs(), 0);
        assert_eq!(source.tree.last_placement_visits(), 0);
        assert_eq!(root_fragment(&scene).commands.as_ptr(), fragment);
    }
    assert_eq!(source.view().calls, calls);
    assert!(!source.has_anim());
    assert!(source.build_frame(&mut text, 400, 300).is_empty());
    assert_eq!(source.view().calls, calls);
    assert_eq!(count_label(&mut source, 0)[0], 0.);
}

#[test]
fn inputs_services_resize_theme_and_font_changes_invalidate_native_samples() {
    let mut source = source(&VirtualClock::default());
    let mut text = TextContext::new();
    sample(&mut source, &mut text, (400, 300), 1.);
    let target = source
        .semantics()
        .node_by_role(SemanticRole::Button, "Increment", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target }));
    sample(&mut source, &mut text, (400, 300), 1.);
    assert_eq!(source.view().count, 1);
    count_label(&mut source, 1);
    let mut calls = source.view().calls;
    source.update(|view| view.incoming = Some(42));
    assert!(source.poll_async());
    sample(&mut source, &mut text, (400, 300), 1.);
    assert_eq!(source.view().calls, calls + 1);
    count_label(&mut source, 42);
    calls += 1;
    sample(&mut source, &mut text, (500, 300), 1.);
    assert_eq!(source.view().calls, calls + 1);
    calls += 1;

    let dpi = sample(&mut source, &mut text, (500, 300), 2.);
    let PaintCommand::Fragment { transform, .. } = &dpi.commands[1] else {
        panic!("expected root scene fragment");
    };
    assert_eq!(transform.as_coeffs()[0], 2.);
    assert_eq!(source.view().calls, calls);

    source.update(|view| view.dark = true);
    sample(&mut source, &mut text, (500, 300), 2.);
    assert_eq!(source.view().calls, calls + 1);
    assert_eq!(
        source.base_color(),
        plico_tree::style::resolve_color(&Theme::dark(), Color::Surface)
    );
    calls += 1;
    let before = count_label(&mut source, 42);
    source.set_font_family("monospace");
    sample(&mut source, &mut text, (500, 300), 2.);
    assert_eq!(source.view().calls, calls + 1);
    assert_ne!(count_label(&mut source, 42), before);
    calls += 1;
    for _ in 0..100 {
        source.request_rebuild();
    }
    sample(&mut source, &mut text, (500, 300), 2.);
    assert_eq!(source.view().calls, calls + 1);
}

#[test]
fn logical_animation_rebuilds_until_finished_and_host_animation_does_not() {
    let clock = VirtualClock::default();
    let mut source = source(&clock);
    source.update(|view| view.logical_animation = true);
    let mut text = TextContext::new();
    sample(&mut source, &mut text, (400, 300), 1.);
    let calls = source.view().calls;
    for _ in 0..4 {
        clock.advance(Duration::from_millis(25)).unwrap();
        sample(&mut source, &mut text, (400, 300), 1.);
    }
    assert_eq!(source.view().calls, calls + 4);
    assert!(!source.has_anim());
    sample(&mut source, &mut text, (400, 300), 1.);
    assert_eq!(source.view().calls, calls + 4);
    source.update(|view| view.fade = true);
    sample(&mut source, &mut text, (400, 300), 1.);
    let calls = source.view().calls;
    assert!(source.has_anim());
    for _ in 0..3 {
        clock.advance(Duration::from_millis(100)).unwrap();
        sample(&mut source, &mut text, (400, 300), 1.);
        assert_eq!(source.view().calls, calls);
        assert_eq!(source.tree.last_layout_runs(), 0);
    }
    assert!(!source.has_anim());
    assert_eq!(source.tree.last_paint_runs(), 0);
}

#[test]
fn preparing_input_commits_geometry_without_executing_the_view_again_on_paint() {
    let mut source = source(&VirtualClock::default());
    let mut text = TextContext::new();
    let old = sample(&mut source, &mut text, (400, 300), 1.);
    source.update(|view| view.count = 123);
    source.prepare_for_event(&mut text).unwrap();
    let calls = source.view().calls;
    count_label(&mut source, 123);
    let new = sample(&mut source, &mut text, (400, 300), 1.);
    assert_eq!(source.view().calls, calls);
    assert_eq!(source.tree.last_layout_runs(), 0);
    assert_ne!(root_fragment(&old).commands, root_fragment(&new).commands);
}

#[test]
fn external_updates_run_every_operation_but_coalesce_into_one_declaration() {
    let mut source = source(&VirtualClock::default());
    let mut text = TextContext::new();
    sample(&mut source, &mut text, (400, 300), 1.);
    let calls = source.view().calls;
    for _ in 0..100 {
        source.update(|view| view.count += 1);
    }
    assert_eq!(source.view().count, 100);
    sample(&mut source, &mut text, (400, 300), 1.);
    assert_eq!(source.view().calls, calls + 1);
    count_label(&mut source, 100);
}
