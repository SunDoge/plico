use plico::{Key, prelude::*};
use plico_renderer::SemanticRole;
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};
use std::cell::Cell;

const COLUMNS: [TableColumnSpec<'static>; 3] = [
    TableColumnSpec {
        width: 150.,
        frozen: true,
        ..TableColumnSpec::new("name", "Name")
    },
    TableColumnSpec {
        width: 105.,
        sortable: true,
        ..TableColumnSpec::new("size", "Size")
    },
    TableColumnSpec {
        width: 105.,
        ..TableColumnSpec::new("kind", "Kind")
    },
];

struct Repository {
    state: OutlineTableState<u64>,
    children: Vec<u64>,
    generation: u64,
    branches_read: usize,
    mounted: usize,
    direction: Direction,
    cell_select: bool,
    expanded_by_input: usize,
    submitted: Vec<u64>,
}

fn label(id: &u64) -> String {
    match id {
        1 => "Workspace".into(),
        2 => "Source".into(),
        3 => "Main".into(),
        9 => "Readme".into(),
        id => format!("File {id}"),
    }
}

impl HostView for Repository {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.mounted = 0;
        let reads = Cell::new(0);
        let response = column(cx)
            .direction(self.direction)
            .children(|cx| {
                outline_table(cx)
                    .height(196.)
                    .row_height(32.)
                    .aria_label("Repository")
                    .cell_select(self.cell_select)
                    .virtual_columns(true)
                    .generation(self.generation)
                    .rows(
                        &mut self.state,
                        &COLUMNS,
                        &[1, 9],
                        |id| {
                            reads.set(reads.get() + 1);
                            match id {
                                1 => Some(&self.children),
                                2 => Some(&[3]),
                                _ => None,
                            }
                        },
                        |&id| Key::Number(id),
                        label,
                        |cx, id, column| match column {
                            0 => {
                                self.mounted += 1;
                                text(cx, label(id)).ellipsis(true);
                            }
                            1 => {
                                text!(cx, "{} KB", id * 8);
                            }
                            _ => {
                                text(cx, if *id < 3 { "Folder" } else { "File" });
                            }
                        },
                    )
            })
            .inner;
        self.branches_read += reads.get();
        self.expanded_by_input += usize::from(response.expansion_changed);
        self.submitted.extend(response.submitted);
    }
}

fn repository(direction: Direction, cell_select: bool) -> Tester<Repository> {
    let mut state = OutlineTableState::default();
    if cell_select {
        state.table.selection = Some(Default::default());
    }
    let mut ui = Tester::new(
        Repository {
            state,
            children: vec![2, 4, 5],
            generation: 1,
            branches_read: 0,
            mounted: 0,
            direction,
            cell_select,
            expanded_by_input: 0,
            submitted: Vec::new(),
        },
        420,
        230,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

#[test]
fn tree_keyboard_depth_and_accessibility_collapse_share_the_table_selection() {
    for (direction, inward) in [
        (Direction::Ltr, "ArrowRight"),
        (Direction::Rtl, "ArrowLeft"),
    ] {
        let mut ui = repository(direction, false);
        let readme = ui.get_by_role(SemanticRole::TreeItem, "Readme").unwrap().id;
        ui.key("Tab").unwrap();
        assert_eq!(
            ui.snapshot().focus,
            Some(ui.get_by_role(SemanticRole::Tree, "Repository").unwrap().id)
        );
        ui.key("ArrowDown").unwrap();
        ui.key(inward).unwrap();
        ui.key(inward).unwrap();
        assert_eq!(ui.view().state.table.selected, Some(Key::Number(2)));
        ui.key(inward).unwrap();
        ui.key(inward).unwrap();
        assert_eq!(ui.view().state.table.selected, Some(Key::Number(3)));
        let main = ui.get_by_role(SemanticRole::TreeItem, "Main").unwrap();
        assert_eq!(main.states.tree_level, Some(3));
        assert_eq!(main.states.set_position, Some(3));
        let tree = ui.get_by_role(SemanticRole::Tree, "Repository").unwrap();
        assert_eq!(tree.active_descendant, Some(main.id));
        assert_eq!(tree.states.column_count, Some(3));
        ui.key("Enter").unwrap();
        assert_eq!(ui.view().submitted, [3]);
        ui.execute(Command::SetExpanded {
            label: "Workspace".into(),
            expanded: false,
        })
        .unwrap();
        assert_eq!(ui.view().state.table.selected, Some(Key::Number(1)));
        assert_eq!(ui.view().state.row_count(), 2);
        assert_eq!(
            ui.get_by_role(SemanticRole::TreeItem, "Readme").unwrap().id,
            readme
        );
        assert_eq!(ui.view().expanded_by_input, 3);
    }
}

#[test]
fn cells_sort_and_follow_their_original_columns_while_tree_arrows_keep_their_behavior() {
    let mut ui = repository(Direction::Ltr, true);
    ui.click("Size").unwrap();
    assert_eq!(ui.view().state.table.sort[0].column, "size");

    let size = ui
        .get_by_role(SemanticRole::ColumnHeader, "Size")
        .unwrap()
        .bounds;
    let item = ui
        .get_by_role(SemanticRole::TreeItem, "Workspace")
        .unwrap()
        .bounds;
    let x = f64::from((size[0] + size[2]) / 2.);
    let y = f64::from((item[1] + item[3]) / 2.);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert_eq!(ui.view().state.table.selected_columns(&COLUMNS), ["size"]);
    ui.key("ArrowRight").unwrap();
    assert!(ui.view().state.is_expanded(&1));
    assert_eq!(ui.view().state.table.selected_columns(&COLUMNS), ["size"]);

    // The disclosure belongs to the original name column even after a move.
    ui.update_view(|repo| repo.state.table.columns.order = vec!["size", "name", "kind"])
        .unwrap();
    let name = ui
        .get_by_role(SemanticRole::ColumnHeader, "Name")
        .unwrap()
        .bounds;
    let x = f64::from(name[0] + 15.);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert!(!ui.view().state.is_expanded(&1));
    assert_eq!(ui.view().state.table.selected, Some(Key::Number(1)));
}

#[test]
fn large_expanded_tree_uses_the_shared_virtual_body_and_generation_cache() {
    let mut ui = repository(Direction::Ltr, false);
    ui.update_view(|repo| {
        repo.children = (100..20_100).collect();
        repo.generation += 1;
        repo.state.set_expanded(1, true);
    })
    .unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().state.row_count(), 20_002);
    assert!(ui.view().mounted < 24);
    let calls = ui.view().branches_read;
    ui.key("Tab").unwrap();
    ui.key("End").unwrap();
    assert_eq!(ui.view().state.table.selected, Some(Key::Number(9)));
    assert_eq!(ui.view().branches_read, calls);
    assert!(ui.view().mounted < 24);
}

#[test]
fn default_disclosure_uses_intermediate_vector_geometry() {
    fn arrow(ui: &Tester<Repository>) -> plico::drawing::BezPath {
        ui.placed_nodes()
            .iter()
            .filter_map(|node| node.paint.widget.as_ref())
            .flat_map(|widget| &widget.commands)
            .find_map(|command| match command {
                plico_renderer::PaintCommand::Stroke { style, shape, .. } if style.width == 1.5 => {
                    Some(shape.clone().into_bez_path())
                }
                _ => None,
            })
            .unwrap()
    }

    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut ui = repository(direction, false);
        let closed = arrow(&ui);
        ui.key("Tab").unwrap();
        ui.key("ArrowDown").unwrap();
        ui.key(if direction == Direction::Rtl {
            "ArrowLeft"
        } else {
            "ArrowRight"
        })
        .unwrap();
        ui.advance(std::time::Duration::from_millis(75)).unwrap();
        let midway = arrow(&ui);
        ui.settle().unwrap();
        let open = arrow(&ui);
        let tip = |path: &plico::drawing::BezPath| match path.elements()[1] {
            kurbo::PathEl::LineTo(p) => p,
            _ => panic!("expected a chevron tip"),
        };
        let center = 8.;
        let sign = if direction == Direction::Rtl { -1. } else { 1. };
        assert_eq!(tip(&closed), kurbo::Point::new(center + sign * 2., center));
        assert!(tip(&midway).y > center && tip(&midway).y < center + 2.);
        assert!((tip(&open).x - center).abs() < 1e-5);
        assert!((tip(&open).y - center - 2.).abs() < 1e-5);
    }
}

#[test]
fn generation_zero_traverses_table_children_and_navigates_the_updated_order() {
    let mut ui = repository(Direction::Ltr, false);
    ui.update_view(|repo| {
        repo.generation = 0;
        repo.state.set_expanded(1, true);
    })
    .unwrap();
    assert_eq!(ui.view().state.row_count(), 5);
    ui.update_view(|repo| repo.children = vec![8]).unwrap();
    assert_eq!(ui.view().state.row_count(), 3);
    assert!(!ui.has_text("Source"));
    assert!(ui.has_text("File 8"));
    ui.key("Tab").unwrap();
    ui.key("Home").unwrap();
    ui.key("ArrowDown").unwrap();
    assert_eq!(ui.view().state.table.selected, Some(Key::Number(8)));
}
