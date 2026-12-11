use plico_renderer::{
    FrameSource, KeyEvent, KeyLocation, KeyPhase, Modifiers, Point, PointerButton, PointerEvent,
    PointerPhase, SemanticAction, SemanticRole, TextContext, UiEvent, WindowMetrics,
    zoom::ZoomSource,
};
use plico_tree::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Demo {
    clicks: Arc<AtomicUsize>,
    buffer: String,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(20.).gap(16.).show(ui, |ui| {
            if button("Counter").width(140.).show(ui).clicked() {
                self.clicks.fetch_add(1, Ordering::Relaxed);
            }
            text_input("Editor", &mut self.buffer).show(ui);
        });
    }
}

fn view(clicks: Arc<AtomicUsize>) -> Demo {
    Demo {
        clicks,
        buffer: "abc".into(),
    }
}

fn setup() -> (ZoomSource, Arc<AtomicUsize>) {
    let clicks = Arc::new(AtomicUsize::new(0));
    (
        ZoomSource::new(Box::new(TreeSource::new(view(clicks.clone())))),
        clicks,
    )
}
#[test]
fn viewport_semantic_bounds_and_pointer_hits_share_the_zoom_factor() {
    let (mut source, clicks) = setup();
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.prepare_layout(&mut text, 900, 760).unwrap();
    let initial = source.semantic_snapshot().unwrap();
    let bounds = initial
        .node_by_role(SemanticRole::Button, "Counter", None)
        .unwrap()
        .bounds;
    source.controller().set(1.5);
    source.poll_async();
    source.prepare_layout(&mut text, 900, 760).unwrap();
    let projected = source.semantic_snapshot().unwrap();
    let button = projected
        .node_by_role(SemanticRole::Button, "Counter", None)
        .unwrap();
    assert!((button.bounds[2] - button.bounds[0]) > (bounds[2] - bounds[0]));
    let point = Point {
        x: f64::from((button.bounds[0] + button.bounds[2]) * 0.5),
        y: f64::from((button.bounds[1] + button.bounds[3]) * 0.5),
    };
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        source.prepare_for_event(&mut text).unwrap();
        assert!(
            source
                .handle_event(UiEvent::Pointer(PointerEvent {
                    phase,
                    position: point,
                    button: Some(PointerButton::Primary),
                    buttons: if phase == PointerPhase::Down { 1 } else { 0 },
                    modifiers: Modifiers::empty(),
                    properties: Default::default()
                }))
                .handled
        );
    }
    source.prepare_layout(&mut text, 900, 760).unwrap();
    assert_eq!(clicks.load(Ordering::Relaxed), 1);
}
#[test]
fn safe_area_stays_in_window_units_when_zoom_changes_between_native_metrics() {
    let (mut source, _) = setup();
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    let metrics = WindowMetrics {
        scale_factor: 2.,
        logical_width: 900,
        logical_height: 760,
        ..Default::default()
    }
    .with_physical_safe_area([48, 0, 0, 20]);
    source.handle_event(UiEvent::WindowMetrics(metrics));
    for factor in [1., 2., 1.] {
        source.controller().set(factor);
        source.prepare_layout(&mut text, 900, 760).unwrap();
        let semantics = source.semantic_snapshot().unwrap();
        let bounds = semantics
            .node_by_role(SemanticRole::Button, "Counter", None)
            .unwrap()
            .bounds;
        let padding = 20. * factor as f32;
        assert_eq!([bounds[0], bounds[1]], [10. + padding, 24. + padding]);
    }
}

#[test]
fn ctrl_shortcuts_change_zoom_and_invalid_factors_are_rejected() {
    let (mut source, _) = setup();
    let controller = source.controller();
    assert!(!controller.set(f64::NAN));
    assert!(!controller.set(0.));
    assert!(!controller.set(4.));
    for (key, expected) in [("+", 1.25), ("=", 1.5), ("-", 1.25), ("0", 1.)] {
        assert!(
            source
                .handle_event(UiEvent::Key(KeyEvent {
                    phase: KeyPhase::Down,
                    key: key.into(),
                    key_without_modifiers: key.into(),
                    code: String::new(),
                    text: None,
                    text_with_all_modifiers: None,
                    location: KeyLocation::Standard,
                    modifiers: Modifiers::CONTROL,
                    repeat: false,
                    synthetic: false
                }))
                .handled
        );
        assert_eq!(controller.factor(), expected);
    }
}
#[test]
fn ime_anchor_and_range_geometry_scale_without_changing_editor_offsets() {
    let (mut source, _) = setup();
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.controller().set(1.5);
    source.prepare_layout(&mut text, 900, 760).unwrap();
    let snapshot = source.semantic_snapshot().unwrap();
    let target = snapshot
        .nodes
        .iter()
        .find(|n| n.label.as_deref() == Some("Editor"))
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Focus { target }));
    source.prepare_layout(&mut text, 900, 760).unwrap();
    let mut plain = TreeSource::new(view(Arc::default()));
    plain.set_semantics_enabled(true);
    plain.prepare_layout(&mut text, 600, 507).unwrap();
    let target = plain
        .semantic_snapshot()
        .unwrap()
        .node_by_role(SemanticRole::TextInput, "Editor", None)
        .unwrap()
        .id;
    assert!(plain.handle_semantic_action(SemanticAction::Focus { target }));
    plain.prepare_layout(&mut text, 600, 507).unwrap();
    let inner = plain.ime_state().expect("Editor must activate IME");
    let projected = source.ime_state().unwrap();
    assert_eq!(projected.cursor_area, inner.cursor_area.map(|n| n * 1.5));
    assert_eq!(projected.selection_utf16, inner.selection_utf16);
    assert_eq!(projected.surrounding_text, "abc");
    assert_eq!(source.ime_text_for_range(0..3), Some("abc".into()));
    assert_eq!(
        source.ime_query_text(1..100).unwrap().actual_range,
        Some(1..3)
    );
    assert_eq!(
        source.ime_bounds_for_range(0..2),
        plain
            .ime_bounds_for_range(0..2)
            .map(|rect| rect.map(|v| v * 1.5))
    );
}
