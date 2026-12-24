use plico_tree::testing::TestView;
use plico_tree::{NodeId, Size, TreeTester, component, prelude::*};

fn label(ui: &mut Ui<'_>, caption: &str) -> NodeId {
    text(caption).key("name").show_with_links(ui).0
}

#[component]
fn pair(ui: &mut Ui<'_>, captions: [&str; 2]) -> [NodeId; 2] {
    [
        component_view(|ui| label(ui, captions[0])).show(ui),
        component_view(|ui: &mut Ui<'_>| label(ui, captions[1])).show(ui),
    ]
}

#[derive(Default)]
struct Layout {
    show_previous: bool,
    ids: [[Option<NodeId>; 2]; 2],
}

impl TreeView for Layout {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            if self.show_previous {
                component_view(|ui: &mut Ui<'_>| pair(ui, ["Previous 1", "Previous 2"])).show(ui);
            }
            self.ids[0] = component_view(|ui: &mut Ui<'_>| pair(ui, ["First 1", "First 2"]))
                .show(ui)
                .map(Some);
            self.ids[1] = component_view(|ui: &mut Ui<'_>| pair(ui, ["Second 1", "Second 2"]))
                .show(ui)
                .map(Some);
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

fn counter(name: &str) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        ui.local(
            || 0usize,
            |count, ui| {
                if button(format!("{name}: {count}")).show(ui).clicked() {
                    *count += 1;
                    ui.request_rebuild();
                }
            },
        );
    })
}

impl TreeView for Counters {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            if self.items.is_empty() {
                counter("First").show(ui);
                counter("Second").show(ui);
            } else {
                for &name in &self.items {
                    row().key(name).show(ui, |inner| counter(name).show(inner));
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
fn declare_label(ui: &mut Ui<'_>, caption: &str) -> NodeId {
    text(caption).show_with_links(ui).0
}

#[test]
fn free_components_keep_distinct_sites_through_conditional_siblings() {
    #[derive(Default)]
    struct View {
        extra: bool,
        ids: Option<[NodeId; 2]>,
    }
    impl TreeView for View {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |child| {
                if self.extra {
                    declare_label(child, "Extra");
                }
                self.ids = Some([
                    declare_label(child, "First"),
                    declare_label(child, "Second"),
                ]);
            });
        }
    }
    let mut test = TreeTester::new(View::default());
    let ids = test.view().ids.unwrap();
    assert_ne!(ids[0], ids[1]);
    test.source.update(|view| view.extra = true);
    test.frame();
    assert_eq!(test.view().ids, Some(ids));
    assert!(test.has_text("Extra"));
}

#[test]
fn business_closure_parameters_do_not_become_ui_bindings() {
    struct State;
    impl State {
        fn scope(&self) -> i32 {
            1
        }
        fn show(&self, _: &State) -> i32 {
            2
        }
    }

    struct View;
    impl TreeView for View {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let values = [State];
            let total: i32 = values.iter().map(|ui| ui.scope()).sum();
            let total = total + values.iter().map(|state| State.show(state)).sum::<i32>();
            text(total.to_string()).show(ui);
        }
    }

    assert!(TreeTester::new(View).has_text("3"));
}

struct Readout<'a> {
    label: &'a str,
    value: &'a str,
}

impl Component for Readout<'_> {
    type Response = [NodeId; 2];

    fn show(self, ui: &mut Ui<'_>) -> Self::Response {
        let caption = text(self.label).show_with_links(ui).0;
        let value = text(self.value).show_with_links(ui).0;
        [caption, value]
    }
}

fn readout<'a>(label: &'a str, value: &'a str) -> impl Component<Response = [NodeId; 2]> + 'a {
    Readout { label, value }
}

#[component]
fn show_readout(ui: &mut Ui<'_>, label: Result<&str, ()>) -> Result<[NodeId; 2], ()> {
    Ok(readout(label?, "30%").show(ui))
}

#[derive(Default)]
struct Readouts {
    updated: bool,
    ids: [[Option<NodeId>; 2]; 2],
}

impl TreeView for Readouts {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            if self.updated {
                readout("Disk", "15%").show(ui);
            }
            let cpu = if self.updated { "45%" } else { "30%" };
            self.ids[0] = readout("CPU", cpu).show(ui).map(Some);
            let memory = readout("Memory", "60%");
            self.ids[1] = memory.show(ui).map(Some);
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
    assert_eq!(test.source.tree.last_created_nodes(), 2);
    assert!(test.has_text("45%"));
}

#[test]
fn component_factory_arguments_can_return_from_the_caller() {
    let view = TestView(|ui| {
        assert_eq!(show_readout(ui, Err(())), Err(()));
        assert!(show_readout(ui, Ok("CPU")).is_ok());
    });
    let test = TreeTester::new(view);
    assert!(test.has_text("CPU"));
    assert_eq!(test.source.tree.last_created_nodes(), 2);
}

#[test]
fn component_literals_blocks_and_free_calls_preserve_early_return() {
    #[component]
    fn show_pair(ui: &mut Ui<'_>, label: Result<&str, ()>) -> Result<(), ()> {
        declare_label(ui, label?);
        Readout {
            label: label?,
            value: "literal",
        }
        .show(ui);
        {
            let value = label?;
            Readout {
                label: value,
                value: "block",
            }
        }
        .show(ui);
        Ok(())
    }

    let view = TestView(|ui| {
        assert_eq!(show_pair(ui, Err(())), Err(()));
        assert_eq!(show_pair(ui, Ok("CPU")), Ok(()));
    });

    let test = TreeTester::new(view);
    assert!(test.has_text("literal"));
    assert!(test.has_text("block"));
}

#[test]
fn retained_hooks_keep_their_slots_when_a_conditional_hook_unmounts() {
    struct View {
        extra: bool,
        count: u32,
        memo_runs: u32,
    }

    impl TreeView for View {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            if self.extra {
                ui.local(String::new, |_, _| {});
            }
            ui.local(
                || 0u32,
                |count, _| {
                    *count += 1;
                    self.count = *count;
                },
            );
            ui.memo((), |ui| {
                self.memo_runs += 1;
                text("Memoized").show(ui);
            });
        }
    }

    let mut test = TreeTester::new(View {
        extra: true,
        count: 0,
        memo_runs: 0,
    });
    let original = test.find("Memoized").unwrap().id;
    let count = test.view().count;
    test.source.update(|view| view.extra = false);
    test.frame();
    assert_eq!(test.view().count, count + 1);
    assert_eq!(test.view().memo_runs, 1);
    assert_eq!(test.find("Memoized").unwrap().id, original);
}

#[test]
fn removing_inline_links_clears_targets_even_when_reusing_a_formatted_label() {
    use plico_renderer::SemanticRole;

    #[derive(Default)]
    struct Caption {
        linked: bool,
        formatted: bool,
        activations: usize,
    }

    impl TreeView for Caption {
        fn show(&mut self, ui: &mut Ui<'_>) {
            if self.linked {
                let link = plico::InlineLink::web(0..4, "https://example.org", "Open").unwrap();
                let (_, event) = text("Read more")
                    .key("caption")
                    .inline_links(&[link])
                    .show_with_links(ui);
                self.activations += usize::from(event.is_some());
            } else if self.formatted {
                text_fmt(format_args!("Read {}", "more"))
                    .key("caption")
                    .show(ui);
            } else {
                text("Read more").key("caption").show(ui);
            }
        }
    }

    let mut ui = TreeTester::new(Caption::default());
    let caption = ui.find("Read more").unwrap().id;
    for formatted in [false, true] {
        ui.source.update(|v| v.linked = true);
        ui.frame();
        ui.press_key("Tab");
        let link = ui.node(SemanticRole::Link, "Read");
        assert_eq!(ui.semantics().focus, Some(link.id));
        ui.press_key("Enter");
        ui.source.update(|v| {
            v.linked = false;
            v.formatted = formatted;
        });
        ui.frame();
        assert_eq!(ui.find("Read more").unwrap().id, caption);
        assert_ne!(ui.semantics().focus, Some(link.id));
        assert!(
            ui.semantics()
                .nodes
                .iter()
                .all(|n| n.role != SemanticRole::Link)
        );
    }
    assert_eq!(ui.view().activations, 2);
}
