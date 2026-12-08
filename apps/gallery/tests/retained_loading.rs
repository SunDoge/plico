use std::time::Duration;

use gallery::component_preview::{ComponentPreview, PreviewView};
use plico_renderer::{FrameSource, SemanticRole, UiEvent, WindowMetrics};
use plico_tree::{Theme, TreeTester, TreeView, Ui};

struct Counted {
    preview: PreviewView,
    declarations: usize,
}

impl TreeView for Counted {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        self.preview.show(ui);
    }
}

#[test]
fn the_loading_catalogue_animates_only_paint_and_pauses_cleanly() {
    let preview = ComponentPreview::from_slug("loading-indicators")
        .unwrap()
        .tree_view(Theme::light());
    let mut ui = TreeTester::new(Counted {
        preview,
        declarations: 0,
    });
    ui.resize(420, 920);

    let count = ui
        .semantics()
        .exposed_nodes()
        .iter()
        .filter(|node| node.role == SemanticRole::ProgressBar && node.numeric_value.is_none())
        .count();
    assert_eq!(count, 29);
    let declarations = ui.view().declarations;
    let initial = ui.scene.flattened().commands;
    ui.advance(Duration::from_millis(40));
    assert_eq!(ui.view().declarations, declarations);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(ui.source.tree.last_paint_runs() >= count);
    assert_ne!(ui.scene.flattened().commands, initial);

    ui.click("Pause animations");
    assert!(
        ui.settle_for(25, Duration::from_millis(16)),
        "pause switch should settle"
    );
    assert!(!ui.frame_pending());
    let paused = ui.scene.flattened().commands;
    ui.advance(Duration::from_millis(320));
    assert_eq!(ui.scene.flattened().commands, paused);

    ui.click("Pause animations");
    assert!(ui.frame_pending());
    ui.source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            ..WindowMetrics::default()
        }));
    ui.frame();
    assert!(!ui.frame_pending());
}
