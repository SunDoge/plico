use plico_tree::{NodeId, Size, TreeTester, component, prelude::*};

#[component]
fn label(ui: &mut Ui<'_>, caption: &str) -> NodeId {
    text(caption).key("name").show_with_links(ui).0
}

#[component]
fn pair(ui: &mut Ui<'_>, captions: [&str; 2]) -> [NodeId; 2] {
    [label(ui, captions[0]), label(ui, captions[1])]
}

#[derive(Default)]
struct Layout {
    show_previous: bool,
    ids: [[Option<NodeId>; 2]; 2],
}

impl TreeView for Layout {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            if self.show_previous {
                pair(ui, ["Previous 1", "Previous 2"]);
            }
            self.ids[0] = pair(ui, ["First 1", "First 2"]).map(Some);
            self.ids[1] = pair(ui, ["Second 1", "Second 2"]).map(Some);
        });
    }
}

#[test]
fn component_keys_are_nested_and_attach_directly_to_the_external_layout() {
    let mut test = TreeTester::new(Layout::default());
    let initial = test.view().ids;
    let ids = initial
        .into_iter()
        .flatten()
        .map(Option::unwrap)
        .collect::<Vec<_>>();
    for (index, id) in ids.iter().enumerate() {
        assert!(!ids[..index].contains(id));
    }
    assert_eq!(test.source.tree.last_created_nodes(), 5);
    let y = |test: &TreeTester<Layout>, id| test.source.tree.rect_of(id).unwrap().y0;
    assert!(
        ids.windows(2)
            .all(|pair| y(&test, pair[1]) > y(&test, pair[0]))
    );

    test.source.update(|view| view.show_previous = true);
    test.frame();
    assert_eq!(test.view().ids, initial);
    assert!(test.text_bounds("Previous 2").unwrap().y0 < y(&test, ids[0]));
    assert_eq!(test.source.tree.last_created_nodes(), 2);
}

struct Counters {
    items: Vec<&'static str>,
}

impl Counters {
    #[component]
    fn item(&self, ui: &mut Ui<'_>, name: &str) {
        ui.local(
            || 0usize,
            |count, ui| {
                if button(format!("{name}: {count}")).show(ui).clicked() {
                    *count += 1;
                    ui.request_rebuild();
                }
            },
        );
    }
}

impl TreeView for Counters {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            if self.items.is_empty() {
                self.item(ui, "First");
                self.item(ui, "Second");
            } else {
                for &name in &self.items {
                    row().key(name).show(ui, |ui| self.item(ui, name));
                }
            }
        });
    }
}

#[test]
fn component_state_follows_the_business_key_in_a_list() {
    let mut test = TreeTester::with_viewport(
        Counters {
            items: vec!["A", "B"],
        },
        Size::new(320., 240.),
    );
    test.click_button("B: 0");
    assert!(test.has_text("B: 1"));
    assert!(test.has_text("A: 0"));
    let initial = test.find("B: 1").unwrap().id;
    test.source.update(|view| view.items.swap(0, 1));
    test.frame();
    assert_eq!(test.find("B: 1").unwrap().id, initial);
    assert!(test.has_text("A: 0"));
}

#[test]
fn separate_component_calls_keep_independent_local_state() {
    let mut test = TreeTester::new(Counters { items: Vec::new() });
    assert_ne!(
        test.find("First: 0").unwrap().id,
        test.find("Second: 0").unwrap().id
    );
    test.click("Second: 0");
    assert!(test.has_text("First: 0"));
    assert!(test.has_text("Second: 1"));
}

#[component]
fn readout(ui: &mut Ui<'_>, label: &str, value: &str) -> [NodeId; 2] {
    let caption = text(label).show_with_links(ui).0;
    let value = text(value).show_with_links(ui).0;
    [caption, value]
}

#[derive(Default)]
struct Readouts {
    updated: bool,
    ids: [[Option<NodeId>; 2]; 2],
}

impl TreeView for Readouts {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            self.ids[0] = readout(ui, "CPU", if self.updated { "45%" } else { "30%" }).map(Some);
            self.ids[1] = readout(ui, "Memory", "60%").map(Some);
        });
    }
}

#[test]
fn component_keeps_instance_and_internal_call_sites_distinct_without_explicit_keys() {
    let mut test = TreeTester::new(Readouts::default());
    let before = test.view().ids;
    let ids: std::collections::HashSet<_> =
        before.into_iter().flatten().map(Option::unwrap).collect();
    assert_eq!(ids.len(), 4);
    for text in ["CPU", "30%", "Memory", "60%"] {
        assert!(test.has_text(text));
    }

    test.source.update(|view| view.updated = true);
    test.frame();
    assert_eq!(test.view().ids, before);
    assert_eq!(test.source.tree.last_created_nodes(), 0);
    assert!(test.has_text("45%"));
}
