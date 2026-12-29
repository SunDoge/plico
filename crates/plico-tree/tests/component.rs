use plico_tree::testing::prelude::*;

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
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            if self.show_previous {
                component_view(|ui: &mut Ui<'_>| pair(ui, ["Previous 1", "Previous 2"])).show(ui);
            }
            self.ids[0] = component_view(|ui: &mut Ui<'_>| pair(ui, ["First 1", "First 2"])).show(ui).map(Some);
            self.ids[1] = component_view(|ui: &mut Ui<'_>| pair(ui, ["Second 1", "Second 2"])).show(ui).map(Some);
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

    test.update(|view| view.show_previous = true);
    assert_eq!(test.view().ids, initial);
    assert!(test.text_bounds("Previous 2").unwrap().y0 < y(&test, ids[0]));
    assert_eq!(test.source.tree.last_created_nodes(), 2);
}

#[test]
fn composed_button_toggles_immediately_and_keeps_its_identity() {
    let mut test = TreeTester::render_with((320., 120.), false, |active, ui| {
        column().show(ui, |ui| {
            row()
                .child(
                    button_base("Switch")
                        .child(text("Mode").semantic_hidden())
                        .toggle_on_click(active),
                )
                .show(ui);
            text(if *active { "On" } else { "Off" }).show(ui);
        });
    });
    let initial = test.expect("Switch").id;
    for label in ["On", "Off"] {
        test.click_button("Switch");
        assert!(test.has_text(label));
        assert_eq!(test.expect("Switch").id, initial);
    }
}

struct Counters {
    items: Vec<&'static str>,
}

fn counter(name: &str) -> impl Component<Response = ()> + '_ {
    component_view(move |ui| {
        ui.local_value(0usize, |count, ui| {
            button(format!("{name}: {count}"))
                .on_click(|| *count += 1)
                .show(ui);
        });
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
                    row().key(name).child(counter(name)).show(ui);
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
        (320., 240.),
    );
    test.click_button("B: 0");
    test.assert_texts(&["B: 1", "A: 0"]);
    let initial = test.expect("B: 1").id;
    test.update(|view| view.items.swap(0, 1));
    assert_eq!(test.expect("B: 1").id, initial);
    assert!(test.has_text("A: 0"));
}

#[test]
fn separate_component_calls_keep_independent_local_state() {
    let mut test = TreeTester::new(Counters { items: Vec::new() });
    assert_ne!(test.expect("First: 0").id, test.expect("Second: 0").id);
    test.click("Second: 0");
    test.assert_texts(&["First: 0", "Second: 1"]);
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
    test.update(|view| view.extra = true);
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

    test.update(|view| view.updated = true);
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
    #[rustfmt::skip]
    fn show_pair(ui: &mut Ui<'_>, label: Result<&str, ()>) -> Result<(), ()> {
        declare_label(ui, label?);
        Readout {
            label: label?,
            value: "literal",
        }.show(ui);
        {
            let value = label?;
            Readout {
                label: value,
                value: "block",
            }
        }.show(ui);
        Ok(())
    }

    let view = TestView(|ui| {
        assert_eq!(show_pair(ui, Err(())), Err(()));
        assert_eq!(show_pair(ui, Ok("CPU")), Ok(()));
    });

    let test = TreeTester::new(view);
    test.assert_texts(&["literal", "block"]);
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
            ui.local_value(0u32, |count, _| {
                *count += 1;
                self.count = *count;
            });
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
    let original = test.expect("Memoized").id;
    let count = test.view().count;
    test.update(|view| view.extra = false);
    assert_eq!(test.view().count, count + 1);
    assert_eq!(test.view().memo_runs, 1);
    assert_eq!(test.expect("Memoized").id, original);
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
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            if self.linked {
                let link = plico::InlineLink::web(0..4, "https://example.org", "Open").unwrap();
                let (_, event) = text("Read more").key("caption").inline_links(&[link]).show_with_links(ui);
                self.activations += usize::from(event.is_some());
            } else if self.formatted {
                text_fmt(format_args!("Read {}", "more")).key("caption").show(ui);
            } else {
                text("Read more").key("caption").show(ui);
            }
        }
    }

    let mut ui = TreeTester::new(Caption::default());
    let caption = ui.expect("Read more").id;
    for formatted in [false, true] {
        ui.update(|v| v.linked = true);
        ui.press_key("Tab");
        let link = ui.node(SemanticRole::Link, "Read");
        ui.assert_focused(link.id);
        ui.press_key("Enter");
        ui.update(|v| {
            v.linked = false;
            v.formatted = formatted;
        });
        assert_eq!(ui.expect("Read more").id, caption);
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

#[test]
fn composed_builders_preserve_child_results_and_identity_without_a_wrapper_node() {
    fn action(label: &str) -> impl Component<Response = plico_tree::InnerResponse<Response>> + '_ {
        row().child(button(label).key("action"))
    }

    #[derive(Default)]
    struct Actions {
        extra: bool,
        saved: bool,
    }

    impl TreeView for Actions {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                if self.extra {
                    action("Cancel").show(ui);
                }
                self.saved |= action("Save").show(ui).inner.clicked();
            });
        }
    }

    let mut ui = TreeTester::new(Actions::default());
    assert_eq!(ui.source.tree.last_created_nodes(), 3);
    let save = ui.expect("Save").id;
    ui.update(|view| view.extra = true);
    assert_eq!(ui.source.tree.last_created_nodes(), 2);
    assert_eq!(ui.expect("Save").id, save);
    ui.click("Cancel");
    assert!(!ui.view().saved);
    ui.click("Save");
    assert!(ui.view().saved);
}
