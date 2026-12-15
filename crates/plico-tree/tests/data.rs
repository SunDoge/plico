use std::cell::Cell;
use std::rc::Rc;

use plico_tree::{Size, TreeTester, prelude::*};

struct DataApp {
    rendered_rows: Rc<Cell<usize>>,
    rating_val: usize,
    page: usize,
    link_clicked: bool,
    outline_open: bool,
    dark: bool,
}

impl Default for DataApp {
    fn default() -> Self {
        Self {
            rendered_rows: Rc::new(Cell::new(0)),
            rating_val: 3,
            page: 1,
            link_clicked: false,
            outline_open: false,
            dark: false,
        }
    }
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
            meter(
                ui,
                "Disk",
                0.72,
                0. ..=1.,
                MeterLevels {
                    warning: Some(0.6),
                    critical: Some(0.85),
                },
            );
            row().gap(12.).align(Align::Center).show(ui, |ui| {
                progress_ring(ui, 0.65, 36.);
                spinner(ui, 28.);
                ruby_text("漢字").annotation("かんじ").show(ui);
            });
            rating(ui, "Score", &mut self.rating_val, 5);
            pagination(ui, &mut self.page, 5);
            if link(ui, "Documentation") {
                self.link_clicked = true;
            }
            fieldset("Metadata").show(ui, |ui| {
                property_field("Engine", "plico-tree").show(ui);
            });
            settings_section(ui, "Appearance", Some("Theme preferences"), |ui| {
                settings_row(ui, "Dark mode", Some("Use dark palette"), |ui| {
                    switch("Dark mode", &mut self.dark).show(ui);
                });
            });
            let cols = [TableColumn::new("Node", 1.), TableColumn::new("Kind", 0.6)];
            table_header(ui, &cols);
            outline_row(ui, "root", 0, false, Some(&mut self.outline_open), &cols, &["crates", "dir"]);
            if self.outline_open {
                outline_row(ui, "child", 1, true, None, &cols, &["plico-tree-child", "crate"]);
            }
        });
    }
}

#[test]
fn data_and_indicator_family_including_100k_virtual_list_works() {
    let mut t = TreeTester::with_viewport(DataApp::default(), Size::new(800., 900.));

    // 100k-row virtual list must only declare a small visible window (< 25 rows)!
    let declared = t.view().rendered_rows.get();
    assert!(
        declared > 0 && declared < 25,
        "expected small visible window, got {declared}"
    );

    // Rating
    let [left, top, right, bottom] = t
        .semantics()
        .node_by_role(plico_renderer::SemanticRole::Slider, "Score", None)
        .unwrap()
        .bounds;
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
    struct Pages(usize);
    impl TreeView for Pages {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if pagination(ui, &mut self.0, usize::MAX) {
                ui.request_rebuild();
            }
        }
    }
    let current = usize::MAX - 1;
    let mut ui = TreeTester::with_viewport(Pages(current), Size::new(900., 300.));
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
    assert_eq!(ui.view().0, usize::MAX);
    assert!(
        ui.semantics()
            .node_by_role(plico_renderer::SemanticRole::Button, "Next page", None)
            .unwrap()
            .disabled
    );
}
