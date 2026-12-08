//! The host must publish compact metrics, geometry and content in the same frame.
use std::time::Duration;

use plico::{Metrics, VirtualClock};
use plico_renderer::{FrameSource, PaintCommand, Scene, SemanticRole, TextContext};
use plico_tree::prelude::*;

const COMPACT_MARKER: Color = Color::Literal(0x2368a2);

#[derive(Default)]
struct App {
    compact: bool,
    declarations: usize,
}

impl TreeView for App {
    fn theme(&self) -> Theme {
        let mut theme = Theme::light();
        if self.compact {
            theme.metrics = Metrics::compact();
        }
        theme
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        let height = f32::from(ui.theme().metrics.control_height);
        column().size_full().gap(10.).show(ui, |ui| {
            button("Regular label").height(height).show(ui);
            button("Second label").height(height).show(ui);
            if self.compact {
                button("Only when compact")
                    .height(height)
                    .background(COMPACT_MARKER)
                    .show(ui);
            }
        });
    }
}

fn frame(source: &mut TreeSource<App>, text: &mut TextContext) -> Scene {
    let mut scene = Scene::new();
    source
        .render_frame(&mut scene, text, (400, 300), 1.)
        .unwrap();
    scene
}

#[test]
fn compact_toggle_publishes_geometry_and_paint_on_the_same_frame() {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(App::default(), clock.clone());
    source.set_semantics_enabled(true);
    let mut text = TextContext::new();
    let initial = frame(&mut source, &mut text);
    let semantics = source.semantics();
    let regular = semantics
        .node_by_role(SemanticRole::Button, "Regular label", None)
        .unwrap();
    assert_eq!(
        regular.bounds[3] - regular.bounds[1],
        f32::from(Theme::light().metrics.control_height)
    );
    assert!(
        semantics
            .node_by_role(SemanticRole::Button, "Only when compact", None)
            .is_none()
    );

    for compact in [true, false] {
        source.update(|view| view.compact = compact);
        clock.advance(Duration::from_millis(16)).unwrap();
        let next = frame(&mut source, &mut text);
        let semantics = source.semantics();
        let expected_height = f32::from(
            if compact {
                Metrics::compact()
            } else {
                Theme::light().metrics
            }
            .control_height,
        );
        let buttons: Vec<_> = semantics
            .nodes
            .iter()
            .filter(|node| node.role == SemanticRole::Button)
            .collect();
        assert_eq!(buttons.len(), if compact { 3 } else { 2 });
        for button in buttons {
            assert_eq!(button.bounds[3] - button.bounds[1], expected_height);
            assert!(button.bounds[2] > button.bounds[0]);
        }
        let labels = next.flattened();
        let marker = plico_tree::style::resolve_color(source.tree.theme(), COMPACT_MARKER);
        let painted_compact_control = labels.commands.iter().any(|command| {
            matches!(command, PaintCommand::Fill { brush: peniko::Brush::Solid(color), .. } if *color == marker)
        });
        assert_eq!(painted_compact_control, compact);
        if compact {
            assert_ne!(initial.flattened().commands, labels.commands);
        } else {
            assert_eq!(initial.flattened().commands, labels.commands);
        }
    }
}

#[test]
fn compact_toggle_leaves_the_following_vsyncs_idle() {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(App::default(), clock.clone());
    let mut text = TextContext::new();
    frame(&mut source, &mut text);
    source.update(|view| view.compact = true);
    clock.advance(Duration::from_millis(16)).unwrap();
    let settled = frame(&mut source, &mut text);
    let declarations = source.view().declarations;

    for tick in 1..6 {
        clock.advance(Duration::from_millis(16)).unwrap();
        let next = frame(&mut source, &mut text);
        assert_eq!(source.view().declarations, declarations, "tick {tick}");
        assert_eq!(source.tree.last_layout_runs(), 0, "tick {tick}");
        assert_eq!(source.tree.last_paint_runs(), 0, "tick {tick}");
        assert_eq!(next.commands, settled.commands, "tick {tick}");
    }
}
