mod support;
use support::{activate, mount, primary_drag};

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{PaintCommand, Point, SemanticRole};
use plico_tree::TreeTester;

fn app() -> TreeTester<RetainedGallery> {
    mount(Page::NodeEditor, 1120., 820.)
}

fn drag(ui: &mut TreeTester<RetainedGallery>, start: [f32; 2], end: [f32; 2]) {
    let point = |[x, y]: [f32; 2]| Point {
        x: x.into(),
        y: y.into(),
    };
    primary_drag(ui, point(start), point(end));
}

fn click_port(ui: &mut TreeTester<RetainedGallery>, label: &str) {
    let [left, top, right, bottom] = ui.find(label).unwrap().bounds;
    assert!(
        (right - left - 18.).abs() < 0.01,
        "{label} has incorrect width"
    );
    assert!(
        (bottom - top - 18.).abs() < 0.01,
        "{label} has incorrect height"
    );
    let x = if label.starts_with("Output") {
        right - 3.
    } else {
        left + 3.
    };
    ui.click_point(x, (top + bottom) * 0.5);
}

#[test]
fn ports_connect_and_selection_deletes_incident_edges() {
    let mut ui = app();
    assert_eq!(ui.view().node_editor.graph.edges.len(), 2);
    click_port(&mut ui, "Output Image source: Image");
    assert!(ui.has_text("Choose a compatible input"));
    click_port(&mut ui, "Input Preview: Mask");
    assert!(ui.has_text("3 nodes · 3 edges"));
    assert!(!ui.has_text("Choose a compatible input"));

    let scene = ui.scene.flattened();
    assert_eq!(
        scene
            .commands
            .iter()
            .filter(|cmd| {
                matches!(cmd, PaintCommand::Stroke { style, shape, .. }
                    if style.width == 2.25
                        && shape.recorded_path_elements().is_some_and(|path| path.len() == 6))
            })
            .count(),
        1
    );

    activate(&mut ui, SemanticRole::Button, "Move Image source");
    assert!(ui.has_text("Selection updated."));
    activate(&mut ui, SemanticRole::Button, "Delete");
    assert_eq!(ui.view().node_editor.graph.nodes.len(), 2);
    assert_eq!(ui.view().node_editor.graph.edges.len(), 1);
    assert!(ui.has_text("2 nodes · 1 edges"));
}

#[test]
fn zoomed_drag_uses_graph_coordinates_and_background_drag_pans() {
    let mut ui = app();
    activate(&mut ui, SemanticRole::Button, "Zoom out");
    let before = ui.view().node_editor.graph.nodes[0].position;
    let zoom = ui.view().node_editor.editor.zoom;
    assert!(zoom < 1.);
    let [left, top, right, bottom] = ui.find("Move Image source").unwrap().bounds;
    let (x, y) = ((left + right) * 0.5, (top + bottom) * 0.5);
    drag(&mut ui, [x, y], [x + 36., y + 24.]);
    let after = ui.view().node_editor.graph.nodes[0].position;
    assert!((after[0] - before[0] - 36. / zoom).abs() < 0.001);
    assert!((after[1] - before[1] - 24. / zoom).abs() < 0.001);

    let before = ui.view().node_editor.editor.pan;
    let [left, _, _, bottom] = ui.find("Pan node canvas").unwrap().bounds;
    drag(
        &mut ui,
        [left + 14., bottom - 70.],
        [left + 38., bottom - 50.],
    );
    assert_eq!(
        ui.view().node_editor.editor.pan,
        [before[0] + 24., before[1] + 20.]
    );
    assert_eq!(ui.view().node_editor.graph.nodes[0].position, after);
    activate(&mut ui, SemanticRole::Button, "Reset");
    assert_eq!(ui.view().node_editor.editor.zoom, 1.);
    assert_eq!(ui.view().node_editor.editor.pan, [28., 28.]);
}
