use plico::{Key, prelude::*};
use plico_renderer::{GesturePhase, Point, SemanticRole, UiEvent, WheelDeltaMode, WheelEvent};
use plico_runtime::{HostView, testing::Tester};
use std::time::Duration;

struct Files {
    table: TableState,
    order: Vec<usize>,
    names: Vec<String>,
    changes: Vec<usize>,
    submitted: Vec<Key>,
    grid: bool,
    fixed: bool,
    rendered: std::ops::Range<usize>,
}

impl HostView for Files {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let columns = [
            TableColumnSpec {
                width: 165.,
                ..TableColumnSpec::new("name", "Name")
            },
            TableColumnSpec {
                width: 94.,
                ..TableColumnSpec::new("size", "Size")
            },
            TableColumnSpec {
                width: 420.,
                ..TableColumnSpec::new("folder", "Folder")
            },
            TableColumnSpec {
                width: 490.,
                ..TableColumnSpec::new("owner", "Owner")
            },
        ];
        let view = table(cx)
            .aria_label("Files")
            .height(195.)
            .virtual_columns(true)
            .cell_select(self.grid);
        let view = if self.fixed {
            view.row_height(36.)
        } else {
            view
        };
        let response = view.rows(
            &mut self.table,
            &columns,
            self.order.len(),
            |index| (self.order[index] as u64).into(),
            |index| format!("Entry {}", self.order[index]),
            |cx, index, column| {
                if column == 0 {
                    let id = self.order[index];
                    if editable_text(cx, &mut self.names[id]).changed() {
                        self.changes.push(id);
                    }
                } else {
                    text(cx, "1 KB");
                }
            },
        );
        self.rendered = response.rendered;
        if let Some(key) = response.submitted {
            self.submitted.push(key);
        }
        button(cx).text("Outside");
    }
}

fn files(grid: bool, fixed: bool) -> Tester<Files> {
    let mut table = TableState::default();
    if grid {
        table.selection = Some(Default::default());
    }
    let mut ui = Tester::new(
        Files {
            table,
            order: (0..80).collect(),
            names: (0..80).map(|index| format!("file-{index}.txt")).collect(),
            changes: Vec::new(),
            submitted: Vec::new(),
            grid,
            fixed,
            rendered: 0..0,
        },
        380,
        270,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

fn click_name<V: HostView>(ui: &mut Tester<V>, label: &str) {
    let [left, top, right, bottom] = ui.get_by_role(SemanticRole::Label, label).unwrap().bounds;
    let (x, y) = (
        f64::from((left + right) / 2.),
        f64::from((top + bottom) / 2.),
    );
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
}

fn scroll<V: HostView>(ui: &mut Tester<V>, delta_x: f64, delta_y: f64) {
    ui.dispatch_event(UiEvent::Wheel(WheelEvent {
        position: Point { x: 118., y: 116. },
        delta_x,
        delta_y,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }))
    .unwrap();
}

#[test]
fn row_owns_rename_keys_click_delay_and_double_click_submission() {
    for grid in [false, true] {
        let mut ui = files(grid, true);
        let owner = ui.get_by_role(SemanticRole::Table, "Files").unwrap().id;
        click_name(&mut ui, "file-1.txt");
        assert_eq!(ui.snapshot().focus, Some(owner));
        assert_eq!(ui.view().table.selected, Some(1_u64.into()));
        ui.key(if cfg!(target_os = "macos") {
            "Enter"
        } else {
            "F2"
        })
        .unwrap();
        let editor = ui
            .get_by_role(SemanticRole::TextInput, "Edit text")
            .unwrap();
        let header = ui.get_by_role(SemanticRole::ColumnHeader, "Name").unwrap();
        assert!(
            editor.bounds[2] <= header.bounds[2],
            "the editor fits its column"
        );
        ui.type_text("beach").unwrap();
        ui.key("Enter").unwrap();
        ui.settle().unwrap();
        assert_eq!(ui.view().names[1], "beach.txt");
        assert_eq!(ui.view().changes, [1]);
        assert!(ui.view().submitted.is_empty());
        assert_eq!(ui.snapshot().focus, Some(owner));

        ui.key("F2").unwrap();
        ui.type_text("discard").unwrap();
        ui.key("Escape").unwrap();
        ui.settle().unwrap();
        assert_eq!(ui.view().changes, [1]);
        assert_eq!(ui.snapshot().focus, Some(owner));

        ui.advance(Duration::from_millis(600)).unwrap();
        click_name(&mut ui, "beach.txt");
        ui.advance(Duration::from_millis(499)).unwrap();
        assert!(
            ui.get_by_role(SemanticRole::TextInput, "Edit text")
                .is_err()
        );
        ui.advance(Duration::from_millis(2)).unwrap();
        ui.type_text("sea").unwrap();
        click_name(&mut ui, "file-0.txt");
        ui.settle().unwrap();
        assert_eq!(ui.view().names[1], "sea.txt");
        assert_eq!(ui.view().changes, [1, 1]);

        ui.advance(Duration::from_millis(600)).unwrap();
        click_name(&mut ui, "file-0.txt");
        click_name(&mut ui, "file-0.txt");
        ui.advance(Duration::from_millis(600)).unwrap();
        assert_eq!(ui.view().submitted, [0_u64.into()]);
        assert!(
            ui.get_by_role(SemanticRole::TextInput, "Edit text")
                .is_err()
        );
    }
}

#[test]
fn a_draft_survives_row_sorting_and_virtual_scroll_then_commits_on_blur() {
    for fixed in [false, true] {
        let mut ui = files(false, fixed);
        click_name(&mut ui, "file-1.txt");
        ui.key("F2").unwrap();
        ui.type_text("saved").unwrap();
        let editor = ui
            .get_by_role(SemanticRole::TextInput, "Edit text")
            .unwrap()
            .id;
        scroll(&mut ui, 700., 1300.);
        ui.settle().unwrap();
        assert!(ui.view().rendered.start > 1);
        assert_eq!(ui.snapshot().focus, Some(editor));
        ui.update_view(|view| view.order.reverse()).unwrap();
        ui.settle().unwrap();
        assert_eq!(ui.snapshot().focus, Some(editor));
        assert_eq!(ui.view().names[1], "file-1.txt");
        ui.click("Outside").unwrap();
        ui.settle().unwrap();
        assert_eq!(ui.view().names[1], "saved.txt");
        assert_eq!(ui.view().changes, [1]);
        assert_eq!(ui.snapshot().focus, Some(ui.find("Outside").unwrap().id));
    }
}

#[test]
fn rename_reveals_the_selected_virtual_row_before_opening_its_editor() {
    let mut ui = files(false, true);
    click_name(&mut ui, "file-1.txt");
    scroll(&mut ui, 0., 1500.);
    ui.settle().unwrap();
    assert!(ui.view().rendered.start > 1);
    assert!(ui.get_by_role(SemanticRole::Label, "file-1.txt").is_err());
    ui.key("F2").unwrap();
    ui.settle().unwrap();
    let editor = ui
        .get_by_role(SemanticRole::TextInput, "Edit text")
        .unwrap();
    assert_eq!(editor.value.as_deref(), Some("file-1.txt"));
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    assert!(ui.view().rendered.contains(&1));
}

struct CollectionFiles {
    grid: bool,
    cursor: Option<usize>,
    outline: OutlineState<usize>,
    rows: Vec<usize>,
    names: Vec<String>,
}

impl HostView for CollectionFiles {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        let names = &mut self.names;
        let mut build = |cx: &mut UiContext<'_>, index| {
            editable_text(cx, &mut names[index]).changed();
        };
        if self.grid {
            grid_view(cx, self.rows.len(), 120., 60.)
                .height(190.)
                .select(&mut self.cursor)
                .cells(
                    |index| self.rows[index],
                    |cx, index| build(cx, self.rows[index]),
                );
        } else {
            outline(cx).height(190.).rows(
                &mut self.outline,
                &self.rows,
                |_| None,
                |id| (*id).into(),
                |id| format!("Entry {id}"),
                |cx, id| build(cx, *id),
            );
        }
        button(cx).text("Outside");
    }
}

#[test]
fn the_shared_editor_stays_alive_when_an_outline_or_grid_row_scrolls_out() {
    for grid in [false, true] {
        let mut ui = Tester::new(
            CollectionFiles {
                grid,
                cursor: None,
                outline: OutlineState::default(),
                rows: (0..125).collect(),
                names: (0..125).map(|index| format!("file-{index}.txt")).collect(),
            },
            380,
            270,
        )
        .unwrap();
        ui.settle().unwrap();
        click_name(&mut ui, "file-1.txt");
        ui.key("F2").unwrap();
        ui.type_text("archived").unwrap();
        let draft = ui
            .get_by_role(SemanticRole::TextInput, "Edit text")
            .unwrap()
            .id;
        scroll(&mut ui, 0., 1400.);
        ui.settle().unwrap();
        assert_eq!(ui.snapshot().focus, Some(draft));
        ui.click("Outside").unwrap();
        ui.settle().unwrap();
        assert_eq!(ui.view().names[1], "archived.txt");
    }
}

#[test]
fn a_grid_editor_keeps_its_identity_when_its_item_moves_to_another_row() {
    let mut ui = Tester::new(
        CollectionFiles {
            grid: true,
            cursor: None,
            outline: OutlineState::default(),
            rows: (0..125).collect(),
            names: (0..125).map(|index| format!("file-{index}.txt")).collect(),
        },
        380,
        270,
    )
    .unwrap();
    ui.settle().unwrap();
    click_name(&mut ui, "file-2.txt");
    ui.key("F2").unwrap();
    ui.type_text("retained").unwrap();
    let editor = ui
        .get_by_role(SemanticRole::TextInput, "Edit text")
        .unwrap();

    ui.resize(260, 270).unwrap();
    ui.settle().unwrap();
    let resized = ui
        .get_by_role(SemanticRole::TextInput, "Edit text")
        .unwrap();
    assert_eq!(resized.id, editor.id);
    assert!(resized.bounds[1] > editor.bounds[1]);
    ui.update_view(|view| view.rows.swap(2, 90)).unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.snapshot().focus, Some(editor.id));
    assert!(
        ui.snapshot()
            .nodes
            .iter()
            .filter(|node| node.role == SemanticRole::ListItem)
            .count()
            < 18
    );
    assert_eq!(ui.view().names[2], "file-2.txt");
    ui.type_text("-draft").unwrap();
    ui.key("Enter").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().names[2], "retained-draft.txt");
    assert_eq!(ui.view().names[90], "file-90.txt");
}

#[test]
fn native_event_flushes_do_not_blur_the_editor_before_text_input() {
    use plico::{KeyEvent, KeyPhase};
    use plico_renderer::{FrameSource, SemanticAction, TextContext};
    use plico_runtime::Source;

    let mut source = Source::new(Files {
        table: TableState::default(),
        order: (0..80).collect(),
        names: (0..80).map(|index| format!("file-{index}.txt")).collect(),
        changes: Vec::new(),
        submitted: Vec::new(),
        grid: false,
        fixed: true,
        rendered: 0..0,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 380, 270);
    let row = source
        .semantics()
        .node_by_role(SemanticRole::Row, "Entry 1", None)
        .unwrap()
        .id;
    assert!(source.handle_semantic_action(SemanticAction::Click { target: row }));
    source.build_frame(&mut text, 380, 270);
    let key = |phase, name| UiEvent::Key(KeyEvent::logical(phase, name, Modifiers::empty()));
    assert!(source.handle_event(key(KeyPhase::Down, "F2")).handled);
    // The native host flushes earlier input before dispatching the next key.
    source.try_prepare_for_event(&mut text).unwrap();
    source.handle_event(key(KeyPhase::Up, "F2"));
    let editor = source.semantics().focus.unwrap();
    // Geometry feedback can leave a second declaration pending.
    source.request_rebuild();
    source.try_prepare_for_event(&mut text).unwrap();
    assert_eq!(source.semantics().focus, Some(editor));
    assert!(
        source
            .handle_event(UiEvent::TextInput("batched".into()))
            .handled
    );
    source.try_prepare_for_event(&mut text).unwrap();
    source.handle_event(key(KeyPhase::Down, "Enter"));
    source.try_prepare_for_event(&mut text).unwrap();
    assert_eq!(source.view().names[1], "batched.txt");
    assert_eq!(source.view().changes, [1]);
}
