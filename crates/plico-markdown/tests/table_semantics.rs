use plico::{GridTemplate, prelude::*};
use plico_markdown::Stream;
use plico_renderer::{
    FrameSource, GesturePhase, KeyEvent, KeyPhase, Modifiers, Point, SemanticAction, SemanticNode,
    SemanticRole, SemanticSnapshot, TextContext, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_runtime::{HostView, Source};

struct Preview(Stream);
impl HostView for Preview {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width_percent(100.)
            .height_percent(100.)
            .scroll_y(true)
            .children(|cx| self.0.show(cx));
    }
}

fn preview(markdown: &str, [width, height]: [u32; 2]) -> (Source<Preview>, TextContext) {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(markdown);
    stream.finish();
    let mut source = Source::new(Preview(stream));
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.build_frame(&mut text, width, height);
    (source, text)
}

fn table(snapshot: &SemanticSnapshot) -> &SemanticNode {
    snapshot
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::Table)
        .unwrap()
}

fn children<'a>(snapshot: &'a SemanticSnapshot, node: &SemanticNode) -> Vec<&'a SemanticNode> {
    node.children
        .iter()
        .map(|id| snapshot.nodes.iter().find(|node| node.id == *id).unwrap())
        .collect()
}

#[test]
fn nested_shared_grid_groups_real_cells_under_stable_rows_and_keeps_header_links() {
    let (mut source, mut text) = preview(
        concat!(
            "> | [Reference](https://example.org/) | Long detail | Blank |\n",
            "> | --- | ---: | --- |\n",
            "> | Intro | A very long intrinsic column text for the horizontal viewport. | |\n",
            "> | After | Last one | x |\n",
        ),
        [220, 260],
    );
    assert!(
        source.placed_nodes().iter().any(|node| {
            let [left, top, right, bottom] = node.rect;
            left == 0.
                && (right - left - 3.).abs() < 0.1
                && bottom - top > 30.
                && node.paint.background.is_some()
        }),
        "the quoted table should retain its leading quote bar"
    );
    let first = source.semantic_snapshot().unwrap();
    let t = table(&first);
    assert_eq!(
        (t.states.row_count, t.states.column_count),
        (Some(3), Some(3))
    );
    let rows = children(&first, t);
    assert_eq!(rows.len(), 3);
    for (row_index, row) in rows.iter().enumerate() {
        assert_eq!(row.role, SemanticRole::Row);
        assert_eq!(row.states.row_index, Some(row_index));
        let cells = children(&first, row);
        assert_eq!(cells.len(), 3);
        for (col, cell) in cells.iter().enumerate() {
            assert_eq!(cell.states.row_index, Some(row_index));
            assert_eq!(cell.states.column_index, Some(col));
            assert_eq!(
                cell.role,
                if row_index == 0 {
                    SemanticRole::ColumnHeader
                } else {
                    SemanticRole::Cell
                }
            );
            assert!(row.bounds[0] <= cell.bounds[0] && row.bounds[2] >= cell.bounds[2]);
            assert!(row.bounds[1] <= cell.bounds[1] && row.bounds[3] >= cell.bounds[3]);
        }
    }
    let header = children(&first, rows[0])[0];
    assert_eq!(header.label.as_deref(), Some("Reference"));
    let link = first
        .node_by_role(SemanticRole::Link, "Reference", None)
        .unwrap();
    let row_ids = t.children.clone();
    assert!(
        source
            .handle_event(UiEvent::Key(KeyEvent::logical(
                KeyPhase::Down,
                "Tab",
                Modifiers::empty()
            )))
            .handled
    );
    source.build_frame(&mut text, 220, 260);
    assert_eq!(source.semantic_snapshot().unwrap().focus, Some(link.id));

    assert!(
        source
            .handle_event(UiEvent::Wheel(WheelEvent {
                position: Point { x: 40., y: 50. },
                delta_x: 100.,
                delta_y: 0.,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }))
            .handled
    );
    source.build_frame(&mut text, 220, 260);
    let scrolled = source.semantic_snapshot().unwrap();
    let grid = table(&scrolled);
    assert_eq!(grid.children, row_ids);
    assert!(children(&scrolled, grid)[0].bounds[0] < rows[0].bounds[0]);
}

#[test]
fn scroll_into_view_on_accessibility_row_reveals_its_cells() {
    let mut markdown = "| Key | Value |\n| --- | --- |\n".to_owned();
    for index in 0..25 {
        markdown.push_str(&format!("| Row {index} | Value {index} |\n"));
    }
    let (mut source, mut text) = preview(&markdown, [280, 160]);
    let snapshot = source.semantic_snapshot().unwrap();
    let before = children(&snapshot, table(&snapshot));
    let bottom = before.last().unwrap();
    assert_eq!(bottom.role, SemanticRole::Row);
    assert_eq!(bottom.states.row_index, Some(25));
    assert!(bottom.bounds[1] > 160.);
    let id = bottom.id;
    assert!(source.handle_semantic_action(SemanticAction::ScrollIntoView { target: id }));
    source.build_frame(&mut text, 280, 160);
    let snapshot = source.semantic_snapshot().unwrap();
    let after = children(&snapshot, table(&snapshot));
    assert_eq!(after.last().unwrap().id, id);
    let bounds = after.last().unwrap().bounds;
    assert!(bounds[1] >= 0. && bounds[3] <= 160.1, "{bounds:?}");
}

#[test]
fn tables_beyond_the_grid_track_budget_report_the_same_row_and_column_contract() {
    let n = GridTemplate::MAX_TRACKS + 1;
    let line = format!("{}|\n", "| check ".repeat(n));
    let markdown = format!("{line}{}|\n{line}", "| --- ".repeat(n));
    let (source, _) = preview(&markdown, [240, 120]);
    let snapshot = source.semantic_snapshot().unwrap();
    let grid = table(&snapshot);
    assert_eq!(
        (grid.states.row_count, grid.states.column_count),
        (Some(2), Some(n))
    );
    let rows = children(&snapshot, grid);
    assert_eq!(rows.len(), 2);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row.role, SemanticRole::Row);
        assert_eq!(row.states.row_index, Some(i));
        let cells = children(&snapshot, row);
        assert_eq!(cells.len(), n);
        assert_eq!(cells.last().unwrap().states.column_index, Some(n - 1));
    }
}

#[test]
fn streamed_rows_keep_their_semantic_identity_as_the_table_grows() {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push("| Key | Value |\n| --- | --- |\n| Before | A |\n");
    let mut source = Source::new(Preview(stream));
    let mut text = TextContext::new();
    source.set_semantics_enabled(true);
    source.build_frame(&mut text, 500, 400);
    let snapshot = source.semantic_snapshot().unwrap();
    let before = table(&snapshot);
    assert_eq!(before.states.row_count, Some(2));

    source.update(|view| view.0.push("| After | B |\n"));
    source.build_frame(&mut text, 500, 400);
    let snapshot = source.semantic_snapshot().unwrap();
    let after = table(&snapshot);
    assert_eq!(after.id, before.id);
    assert_eq!(after.states.row_count, Some(3));
    assert_eq!(after.children[..2], before.children);
    assert_eq!(children(&snapshot, after)[2].states.row_index, Some(2));
}
