use std::time::Duration;

use plico::{Animation, DisplayPreferences, Easing, VirtualClock};
use plico_renderer::{FrameSource, PaintCommand, Scene, SemanticAction, TextContext};
use plico_tree::{Size, Tree, TreeTester, prelude::*};

const TWEEN: Animation = Animation::tween(Duration::from_millis(200), Easing::Linear);
const VIEWPORT: Size = Size::new(800., 30_000.);

struct Sparse {
    labels: Vec<String>,
    fade: bool,
    wider: bool,
    animate: bool,
    calls: usize,
}

impl Sparse {
    fn new() -> Self {
        Self {
            labels: (0..1000).map(|i| format!("Row {i}")).collect(),
            fade: false,
            wider: false,
            animate: true,
            calls: 0,
        }
    }
}

impl TreeView for Sparse {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().align(Align::Start).show(ui, |ui| {
            for (i, label) in self.labels.iter().enumerate() {
                let row = row()
                    .key(i)
                    .group(label.as_str())
                    .width(if i == 0 && self.wider { 300. } else { 100. })
                    .height(24.)
                    .shrink(0.)
                    .opacity(if i == 0 && self.fade { 0.2 } else { 1. });
                let row = if i == 0 && self.animate {
                    row.animate_style(TWEEN)
                } else {
                    row
                };
                row.show(ui, |ui| {
                    text(label.as_str()).ellipsis(true).show(ui);
                });
            }
        });
    }
}

fn geometry<V: TreeView>(ui: &TreeTester<V>, label: &str) -> (u64, [f32; 4]) {
    let node = ui.find(label).unwrap();
    (node.id, node.bounds)
}

fn first_width(ui: &TreeTester<Sparse>) -> f32 {
    let (_, bounds) = geometry(ui, "Row 0");
    bounds[2] - bounds[0]
}

fn row_geometry(ui: &TreeTester<Sparse>) -> Vec<(u64, [f32; 4])> {
    ui.semantics()
        .nodes
        .iter()
        .filter(|node| node.role == plico_renderer::SemanticRole::Group)
        .map(|node| (node.id, node.bounds))
        .collect()
}

fn root(scene: &Scene) -> &Scene {
    scene
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::Fragment { scene, .. } => Some(scene),
            _ => None,
        })
        .unwrap()
}

fn opacity(ui: &TreeTester<Sparse>) -> f32 {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::PushLayer { alpha, .. } => Some(*alpha),
            _ => None,
        })
        .unwrap_or(1.)
}

#[test]
fn foreground_blur_animates_with_opacity_using_one_cached_paint_layer() {
    struct Filtered(bool);
    impl TreeView for Filtered {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .group("Filtered")
                .size(100., 24.)
                .opacity(if self.0 { 0.5 } else { 1. })
                .blur(if self.0 { 4. } else { 0. })
                .show_animated(ui, TWEEN, |ui| {
                    text("Label").show(ui);
                });
        }
    }
    let mut ui = TreeTester::with_viewport(Filtered(false), Size::new(320., 200.));
    let geometry_before = geometry(&ui, "Filtered");
    ui.source.update(|view| view.0 = true);
    ui.frame();
    ui.advance(Duration::from_millis(100));

    let flattened = ui.scene.flattened();
    let layers: Vec<_> = flattened
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::PushLayer { alpha, filter, .. } => {
                Some((*alpha, filter.map(|blur| blur.sigma)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(layers, [(0.75, Some(2.))]);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(geometry(&ui, "Filtered"), geometry_before);
}

#[test]
fn word_reveal_and_inline_highlight_leave_the_shaped_paragraph_in_layout() {
    use plico_tree::widgets::{TextHighlight, interaction::WordReveal};

    struct Reply(f32, Vec<kurbo::Rect>);
    impl TreeView for Reply {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let answer = "Answer with a source";
            let reveal = WordReveal {
                start: 0.,
                stagger: 0.08,
                fade: 0.3,
                easing: Easing::EaseOut,
                weight: 400,
            };
            let theme = *ui.theme();
            let brush = theme.with_alpha(Color::Accent, reveal.opacity(3, self.0));
            let shades = reveal.spans(answer, &[], Color::Foreground, self.0, theme);
            let id = text(answer)
                .line_height(22.)
                .spans(&shades)
                .highlights(&[TextHighlight {
                    range: 14..20,
                    color: brush,
                    radius: 4.,
                }])
                .show_id(ui);
            self.1 = ui.text_range_rects(id, 14..20);
        }
    }
    let mut ui = TreeTester::with_viewport(Reply(0., Vec::new()), Size::new(280., 140.));
    let before = geometry(&ui, "Answer with a source");
    let quiet_scene = ui.scene.clone();
    let mut first_range = None;
    for age in [0.18, 0.43, 0.75] {
        ui.source.update(|view| view.0 = age);
        ui.frame();
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
        assert_eq!(geometry(&ui, "Answer with a source"), before);
        let [rect] = ui.view().1.as_slice() else {
            panic!("expected one source rectangle");
        };
        assert!(rect.width() > 0. && rect.height() > 0.);
        assert_eq!(*first_range.get_or_insert(*rect), *rect);
    }
    assert_ne!(ui.scene.flattened(), quiet_scene.flattened());
}

#[test]
fn sparse_paint_animation_touches_only_active_path_and_skips_layout() {
    let mut ui = TreeTester::with_viewport(Sparse::new(), VIEWPORT);
    let geometry = row_geometry(&ui);
    assert_eq!(geometry.len(), 1000);
    let original = ui.scene.clone();
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 0);
    assert!(root(&original).shares_commands_with(root(&ui.scene)));

    ui.source.update(|view| view.fade = true);
    ui.frame();
    let calls = ui.view().calls;
    for expected in [0.6, 0.2] {
        ui.advance(Duration::from_millis(100));
        assert_eq!(ui.view().calls, calls);
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
        assert_eq!(ui.source.tree.last_placement_visits(), 0);
        // Only the ancestor fragments containing the opacity layer are rebuilt.
        assert_eq!(ui.source.tree.last_paint_runs(), 2);
        assert_eq!(row_geometry(&ui), geometry);
        assert!((opacity(&ui) - expected).abs() < 0.001);
    }
    let settled = ui.scene.clone();
    assert_ne!(settled.flattened(), original.flattened());
    ui.frame();
    assert!(!ui.frame_pending());
    assert_eq!(ui.source.tree.last_paint_runs(), 0);
    assert!(root(&settled).shares_commands_with(root(&ui.scene)));
}

#[test]
fn sparse_layout_animation_updates_only_the_changed_row_geometry() {
    let mut ui = TreeTester::with_viewport(Sparse::new(), VIEWPORT);
    let original = row_geometry(&ui);
    let cold_calls = ui.view().calls;
    ui.frame();
    assert_eq!(ui.view().calls, cold_calls);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 0);
    ui.source.update(|view| view.wider = true);
    ui.frame();
    let calls = ui.view().calls;
    for width in [200., 300.] {
        ui.advance(Duration::from_millis(100));
        assert_eq!(first_width(&ui), width);
        assert_eq!(ui.view().calls, calls);
        let layouts = ui.source.tree.last_layout_runs();
        assert!(
            (1..=12).contains(&layouts),
            "unrelated rows ran layout: {layouts}"
        );
        assert!(ui.source.tree.last_paint_runs() > 0);
        assert_eq!(row_geometry(&ui)[1..], original[1..]);
        assert_eq!(geometry(&ui, "Row 0").0, original[0].0);
    }
    assert!(!ui.frame_pending());
    ui.frame();
    assert_eq!(ui.view().calls, calls);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 0);
}

#[test]
fn settling_patches_the_changed_label_and_keeps_its_sibling_fragment() {
    #[derive(Default)]
    struct Counter(u32);
    impl TreeView for Counter {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                text(format!("Count: {}", self.0)).show(ui);
                if button("Increment").show(ui).clicked() {
                    self.0 += 1;
                }
                text("Unchanged sibling").show(ui);
            });
        }
    }
    let mut ui = TreeTester::new(Counter::default());
    let before = ui.scene.clone();
    let before_sibling = geometry(&ui, "Unchanged sibling");
    ui.click("Increment");
    assert_eq!(ui.view().0, 1);
    assert!(ui.has_text("Count: 1"));
    assert!(!ui.has_text("Count: 0"));
    assert_eq!(geometry(&ui, "Unchanged sibling"), before_sibling);
    fn last_fragment(scene: &Scene) -> &Scene {
        scene
            .commands
            .iter()
            .rev()
            .find_map(|command| match command {
                PaintCommand::Fragment { scene, .. } => Some(scene),
                _ => None,
            })
            .unwrap()
    }
    fn sibling(scene: &Scene) -> &Scene {
        last_fragment(last_fragment(root(scene)))
    }
    assert!(sibling(&before).shares_commands_with(sibling(&ui.scene)));
}

#[test]
fn disabling_transition_midflight_commits_current_target() {
    for system_preference in [false, true] {
        let mut ui = TreeTester::with_viewport(Sparse::new(), VIEWPORT);
        ui.source.update(|view| {
            view.fade = true;
            view.wider = true;
        });
        ui.frame();
        ui.advance(Duration::from_millis(50));
        assert_eq!(first_width(&ui), 150.);
        assert!(ui.frame_pending());
        if system_preference {
            ui.source.tree.set_display_preferences(DisplayPreferences {
                reduce_motion: true,
                ..Default::default()
            });
        } else {
            ui.source.update(|view| view.animate = false);
        }
        ui.frame();
        assert_eq!(first_width(&ui), 300.);
        assert_eq!(opacity(&ui), 0.2);
        assert!(!ui.frame_pending());
    }
}

#[test]
fn manual_declaration_preserves_pending_layout_until_commit() {
    let mut tree = Tree::new();
    let mut text = TextContext::new();
    let mut id = None;
    let mut show = |tree: &mut Tree, width| {
        tree.declare(|ui| {
            column().align(Align::Start).show(ui, |ui| {
                let (node, _) = row().width(width).height(24.).show_id(ui, |_| {});
                if let Some(previous) = id {
                    assert_eq!(node, previous);
                }
                id = Some(node);
            });
        });
        id.unwrap()
    };
    let viewport = Size::new(400., 300.);
    let node = show(&mut tree, 100.);
    tree.layout(&mut text, viewport);
    assert_eq!(tree.rect_of(node).unwrap().width(), 100.);
    assert_eq!(show(&mut tree, 300.), node);
    assert_eq!(tree.rect_of(node).unwrap().width(), 100.);
    tree.layout(&mut text, viewport);
    assert_eq!(tree.rect_of(node).unwrap().width(), 300.);
}

#[test]
fn disabled_and_focus_paint_updates_preserve_geometry() {
    struct Controls(bool);
    impl TreeView for Controls {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                button("A").disabled(self.0).show(ui);
                button("B").show(ui);
            });
        }
    }
    let mut ui = TreeTester::new(Controls(false));
    let (a, a_bounds) = geometry(&ui, "A");
    let (b, b_bounds) = geometry(&ui, "B");
    let ring = |ui: &TreeTester<Controls>| {
        ui.scene
            .flattened()
            .commands
            .iter()
            .any(|cmd| matches!(cmd, PaintCommand::Stroke { style, .. } if style.width == 2.))
    };
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: a })
    );
    ui.frame();
    ui.advance(Duration::from_millis(200));
    assert!(ring(&ui));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.source.update(|state| state.0 = true);
    ui.frame();
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(ui.semantics().focus.is_none());
    assert!(!ring(&ui));
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: a })
    );
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: b })
    );
    ui.frame();
    ui.advance(Duration::from_millis(200));
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(geometry(&ui, "A"), (a, a_bounds));
    assert_eq!(geometry(&ui, "B"), (b, b_bounds));
    assert!(ring(&ui));
}

#[test]
fn old_scene_survives_event_geometry_preparation_and_subsequent_paint() {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(Sparse::new(), clock.clone());
    source.set_semantics_enabled(true);
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    source
        .render_frame(&mut scene, &mut text, (800, 30_000), 1.)
        .unwrap();
    let original = scene.clone();
    let flat = original.flattened();
    source.update(|view| {
        view.wider = true;
        view.fade = true;
    });
    source.prepare_for_event(&mut text).unwrap();
    clock.advance(Duration::from_millis(100)).unwrap();
    source.prepare_for_event(&mut text).unwrap();
    let snapshot = source.semantics();
    let row = snapshot
        .node_by_role(plico_renderer::SemanticRole::Group, "Row 0", None)
        .unwrap();
    assert_eq!(row.bounds[2] - row.bounds[0], 200.);
    assert_eq!(scene.flattened(), flat);

    source.prepare_layout(&mut text, 800, 30_000).unwrap();
    assert_eq!(scene.flattened(), flat);
    source
        .render_frame(&mut scene, &mut text, (800, 30_000), 1.)
        .unwrap();
    assert!(!root(&original).shares_commands_with(root(&scene)));
    assert_ne!(scene.flattened(), flat);
    assert_eq!(original.flattened(), flat);
}
