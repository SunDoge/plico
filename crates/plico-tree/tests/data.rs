use std::{cell::Cell, rc::Rc};

use plico_tree::testing::prelude::*;

#[derive(plico::Defaults)]
struct DataApp {
    #[initial(Rc::new(Cell::new(0)))]
    rendered_rows: Rc<Cell<usize>>,
    #[initial(3)]
    rating_val: usize,
    #[initial(1)]
    page: usize,
    link_clicked: bool,
    outline_open: bool,
    dark: bool,
}

impl TreeView for DataApp {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.rendered_rows.set(0);
        let counter = Rc::clone(&self.rendered_rows);
        scroll().size_full().padding(16.).gap(12.).show(ui, |ui| {
            // 100,000-row virtual list: only visible rows + overscan should be declared!
            each(0..100_000).item_height(32.).height(200.).show(ui, move |ui, i| {
                counter.set(counter.get() + 1);
                fmt!("Row #{i}").show(ui);
            });
            gauge("Disk", 0.72, 0. ..=1.).levels(MeterLevels {
                warning: Some(0.6),
                critical: Some(0.85),
            }).show(ui);
            control_row(12.).show(ui, |ui| {
                progress_ring(0.65, 36.).show(ui);
                spinner(28.).show(ui);
                ruby_text("漢字").annotation("かんじ").show(ui);
            });
            rating(ui, "Score", &mut self.rating_val, 5);
            pagination(ui, &mut self.page, 5);
            if link(ui, "Documentation") {
                self.link_clicked = true;
            }
            fieldset("Metadata").child(property_field("Engine", "plico-tree")).show(ui);
            settings_section(ui, "Appearance", Some("Theme preferences"), |ui| {
                settings_row(ui, "Dark mode", Some("Use dark palette"), |ui| {
                    switch("Dark mode", &mut self.dark).show(ui);
                });
            });
            let cols = [TableColumn::new("Node", 1.), TableColumn::new("Kind", 0.6)];
            table_header(&cols).show(ui);
            table_row("root", &cols, &["crates", "dir"]).outline(0, Some(&mut self.outline_open)).show(ui);
            if self.outline_open {
                table_row("child", &cols, &["plico-tree-child", "crate"]).selected(true).outline(1, None).show(ui);
            }
        });
    }
}

#[test]
fn data_and_indicator_family_including_100k_virtual_list_works() {
    let mut t = TreeTester::with_viewport(DataApp::default(), (800., 900.));

    // 100k-row virtual list must only declare a small visible window (< 25 rows)!
    let declared = t.view().rendered_rows.get();
    assert!(
        declared > 0 && declared < 25,
        "expected small visible window, got {declared}"
    );

    // Rating
    let [left, top, right, bottom] = t.node_bounds(SemanticRole::Slider, "Score");
    t.click_point(right - (right - left) / 10., (top + bottom) * 0.5);
    assert_eq!(t.view().rating_val, 5);

    // Pagination
    t.click("Next page");
    assert_eq!(t.view().page, 2);

    // Link
    t.click("Documentation");
    assert!(t.view().link_clicked);

    // Settings row switch
    t.click("Dark mode");
    assert!(t.view().dark);

    // Outline row expand
    assert!(!t.has_text("plico-tree-child"));
    t.click("crates");
    assert!(t.view().outline_open);
    assert!(t.has_text("plico-tree-child"));
}

#[test]
fn pagination_keeps_the_active_page_and_endpoints_for_the_largest_count() {
    let current = usize::MAX - 1;
    let mut ui = TreeTester::render_with((900., 300.), current, |state: &mut usize, ui| {
        if pagination(ui, state, usize::MAX) {
            ui.request_rebuild();
        }
    });
    let snapshot = ui.semantics();
    let pages: Vec<_> = snapshot
        .nodes
        .iter()
        .filter(|node| {
            node.label
                .as_deref()
                .is_some_and(|label| label.starts_with("Page "))
        })
        .collect();
    assert!(pages.len() <= 5);
    assert!(
        pages
            .iter()
            .any(|node| node.label.as_deref() == Some("Page 1"))
    );
    let label = format!("Page {current}");
    let active = pages
        .iter()
        .find(|node| node.label.as_deref() == Some(label.as_str()))
        .unwrap();
    assert_eq!(
        active.states.current,
        Some(plico_renderer::SemanticCurrent::Page)
    );
    ui.click("Next page");
    assert_eq!(ui.view().model, usize::MAX);
    assert!(ui.node(SemanticRole::Button, "Next page").disabled);
}

#[test]
fn outline_preserves_business_keys_across_rows_cells_and_collapse() {
    let mut state = OutlineState::default();
    state.set_expanded("root", true);
    state.selection = Some(Default::default());
    let mut t = TreeTester::render_with((320., 240.), (state, false), |(state, cells), ui| {
        let list = outline(
            &["root"],
            |id| (*id == "root").then_some(&["child"][..]),
            |id| *id,
        )
        .generation(1);
        if *cells {
            list.show_cells(ui, state, &[TableColumnSpec::new("Name")], |ui, id, _| {
                text(*id).show(ui);
            });
        } else {
            list.show(ui, state, |ui, id| text(*id).show(ui));
        }
    });
    t.click("child");
    assert_eq!(t.view().model.0.selected, Some("child"));
    t.update(|app| app.model.1 = true);
    assert_eq!(
        t.node(SemanticRole::TreeItem, "child").states.selected,
        Some(true)
    );
    t.update(|app| {
        app.model.0.set_expanded("root", false);
    });
    assert!(t.find("child").is_none());
    assert_eq!(t.view().model.0.selected, Some("root"));
    assert_eq!(t.view().model.0.selection, Some(["root"].into()));
}

#[test]
fn stale_click_cannot_index_past_a_shorter_table() {
    let mut t = TreeTester::render_with(
        (340., 220.),
        (TableState::default(), vec![1usize, 2, 3]),
        |(state, rows), ui| {
            data_table(&*rows, |&id| id.into(), |id| format!("Row {id}"))
                .section_headers(|id| *id == 1)
                .show(ui, state, &[TableColumnSpec::new("ID")], |ui, id, _| {
                    text(id.to_string()).show(ui)
                });
        },
    );
    let at = Point::center_of(t.node_bounds(SemanticRole::Row, "Row 3"));
    // The model shrinks before the input for the last presented frame arrives.
    t.view_mut().model.1.truncate(2);
    t.handle_event(UiEvent::mouse_drag(
        PointerPhase::Down,
        at,
        Modifiers::empty(),
    ))
    .assert_handled();
    t.frame();
    assert!(t.view().model.0.selected.is_none());
    assert!(t.find("Row 3").is_none());
    t.click("Row 2");
    assert_eq!(t.view().model.0.selected, Some(2usize.into()));
}

#[test]
fn virtual_grid_only_reads_offscreen_labels_during_search() {
    let mut t = TreeTester::render_with(
        (356., 200.),
        (None, Cell::new(0)),
        |(selected, calls), ui| {
            let label = |i: usize| {
                calls.set(calls.get() + 1);
                match i {
                    9 => "Zinc".to_owned(),
                    10 => "Été".to_owned(),
                    12 => "Étude".to_owned(),
                    _ => format!("File {i}"),
                }
            };
            virtual_grid_view(0..100_000, |i| i, label)
                .cell_size(100., 48.)
                .height(120.)
                .select(selected)
                .show(ui, |ui, i| text(i.to_string()).show(ui));
        },
    );
    assert!(t.view().model.1.get() < 100);
    t.press_keys(&["Tab", "Home", "ArrowDown", "ArrowRight"]);
    assert_eq!(t.view().model.0, Some(4));
    t.press_key("End");
    assert_eq!(t.view().model.0, Some(99_999));
    assert_eq!(
        t.node(SemanticRole::ListItem, "File 99999").states.selected,
        Some(true)
    );
    t.press_key("z");
    assert_eq!(t.view().model.0, Some(9));
    assert_eq!(
        t.node(SemanticRole::ListItem, "Zinc").states.selected,
        Some(true)
    );
    t.advance(Duration::from_secs(2));
    t.press_key("é");
    assert_eq!(t.view().model.0, Some(10));
    t.press_key("É");
    assert_eq!(t.view().model.0, Some(12));
}
