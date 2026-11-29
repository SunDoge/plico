//! MyGO ui/treebase_test.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.
use plico::prelude::*;
use plico_renderer::{SemanticNode, SemanticRole};
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

#[derive(Default)]
struct Demo {
    src: bool,
    cmd: bool,
    rtl: bool,
    selected: Option<&'static str>,
    activations: usize,
}

#[component]
fn tree_row(
    cx: &mut UiContext<'_>,
    name: &'static str,
    open: Option<&mut bool>,
    selected: bool,
    children: impl FnOnce(&mut UiContext<'_>),
) -> bool {
    tree_item_base(cx, name, open)
        .key(name)
        .selected(selected)
        .children(
            |row, state| {
                row.height(28.)
                    .gap(4.)
                    .padding_left(state.depth as f32 * 12.)
                    .children(|cx| {
                        if let Some(open) = state.expanded {
                            tree_disclosure(cx, "Disclosure", |button| {
                                button.width(20.).height(24.).children(|cx| {
                                    text(cx, if open { "−" } else { "+" });
                                })
                            });
                        }
                        text(cx, name).weight(if selected { 650 } else { 400 });
                    })
            },
            |group| {
                group.gap(2.).children(children);
            },
        )
        .response
        .clicked()
}

impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .align(Align::Stretch)
            .padding(16.)
            .gap(6.)
            .children(|cx| {
                button(cx).text("Before");
                tree_base(cx)
                    .direction(if self.rtl {
                        Direction::Rtl
                    } else {
                        Direction::Ltr
                    })
                    .gap(2.)
                    .children(|cx| {
                        let selected = self.selected;
                        let mut chosen = None;
                        if tree_row(
                            cx,
                            "src",
                            Some(&mut self.src),
                            selected == Some("src"),
                            |cx| {
                                if tree_row(
                                    cx,
                                    "main.go",
                                    None,
                                    selected == Some("main.go"),
                                    |_| {},
                                ) {
                                    chosen = Some("main.go");
                                }
                                if tree_row(
                                    cx,
                                    "cmd",
                                    Some(&mut self.cmd),
                                    selected == Some("cmd"),
                                    |cx| {
                                        if tree_row(
                                            cx,
                                            "tool.go",
                                            None,
                                            selected == Some("tool.go"),
                                            |_| {},
                                        ) {
                                            chosen = Some("tool.go");
                                        }
                                    },
                                ) {
                                    chosen = Some("cmd");
                                }
                                if tree_row(cx, "mux.go", None, selected == Some("mux.go"), |_| {})
                                {
                                    chosen = Some("mux.go");
                                }
                            },
                        ) {
                            chosen = Some("src");
                        }
                        if tree_row(cx, "go.mod", None, selected == Some("go.mod"), |_| {}) {
                            chosen = Some("go.mod");
                        }
                        if tree_row(cx, "go.sum", None, selected == Some("go.sum"), |_| {}) {
                            chosen = Some("go.sum");
                        }
                        if chosen.is_some() {
                            self.selected = chosen;
                            self.activations += 1;
                        }
                    });
                button(cx).text("After");
            });
    }
}

fn item(ui: &Tester<Demo>, label: &str) -> SemanticNode {
    ui.get_by_role(SemanticRole::TreeItem, label).unwrap()
}

fn focus(ui: &Tester<Demo>, label: &str) {
    assert_eq!(
        ui.snapshot().focus,
        Some(ui.find(label).unwrap().id),
        "{label}"
    );
}

#[test]
fn tree_remembers_one_tab_stop_by_key_and_uses_visible_rows() {
    let mut ui = Tester::new(Demo::default(), 420, 330).unwrap();
    ui.key("Tab").unwrap();
    focus(&ui, "Before");
    ui.key("Tab").unwrap();
    focus(&ui, "src");
    ui.key("ArrowDown").unwrap();
    focus(&ui, "go.mod");
    ui.key("Tab").unwrap();
    focus(&ui, "After");
    ui.dispatch_event(plico_renderer::UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Tab",
        Modifiers::SHIFT,
    )))
    .unwrap();
    focus(&ui, "go.mod");
    let id = item(&ui, "go.mod").id;
    ui.update_view(|view| view.src = true).unwrap();
    assert_eq!(item(&ui, "go.mod").id, id);
    focus(&ui, "go.mod");

    for (key, label) in [
        ("Home", "src"),
        ("ArrowUp", "src"),
        ("ArrowDown", "main.go"),
        ("ArrowDown", "cmd"),
        ("ArrowRight", "cmd"),
        ("ArrowRight", "tool.go"),
        ("ArrowLeft", "cmd"),
        ("ArrowLeft", "cmd"),
        ("ArrowDown", "mux.go"),
        ("ArrowLeft", "src"),
        ("End", "go.sum"),
        ("ArrowDown", "go.sum"),
        ("m", "main.go"),
        ("m", "mux.go"),
    ] {
        ui.key(key).unwrap();
        focus(&ui, label);
    }
    assert_eq!(ui.view().activations, 0);
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().selected, Some("mux.go"));
    assert_eq!(ui.view().activations, 1);
    assert!(!ui.view().cmd);
}

#[test]
fn child_groups_expose_hierarchy_sizes_and_semantic_disclosure() {
    let mut ui = Tester::new(Demo::default(), 420, 330).unwrap();
    assert!(ui.get_by_role(SemanticRole::TreeItem, "main.go").is_err());
    ui.execute(Command::SetExpanded {
        label: "src".into(),
        expanded: true,
    })
    .unwrap();
    let src = item(&ui, "src");
    let main = item(&ui, "main.go");
    assert_eq!(src.states.expanded, Some(true));
    assert_eq!(src.states.tree_level, Some(1));
    assert_eq!(main.states.tree_level, Some(2));
    assert_eq!(main.states.set_position, Some(2));
    assert_eq!(main.states.set_size, Some(6));
    let semantics = ui.snapshot();
    assert!(semantics.nodes.iter().any(|node| {
        src.children.contains(&node.id)
            && node.role == SemanticRole::Group
            && node.children.contains(&main.id)
    }));

    ui.execute(Command::SetExpanded {
        label: "cmd".into(),
        expanded: true,
    })
    .unwrap();
    let tool = item(&ui, "tool.go");
    assert_eq!(tool.states.tree_level, Some(3));
    assert_eq!(tool.states.set_position, Some(4));
    assert_eq!(tool.states.set_size, Some(7));

    ui.execute(Command::Focus {
        role: "treeitem".into(),
        label: "tool.go".into(),
        occurrence: None,
    })
    .unwrap();
    focus(&ui, "tool.go");
    ui.execute(Command::SetExpanded {
        label: "src".into(),
        expanded: false,
    })
    .unwrap();
    assert!(ui.get_by_role(SemanticRole::TreeItem, "tool.go").is_err());
    focus(&ui, "src");
    assert_eq!(ui.view().activations, 0);
}

#[test]
fn custom_disclosure_uses_pointer_and_rtl_reverses_navigation() {
    let mut ui = Tester::new(
        Demo {
            rtl: false,
            ..Default::default()
        },
        420,
        330,
    )
    .unwrap();
    let [x0, y0, _, y1] = item(&ui, "src").bounds;
    let (x, y) = (f64::from(x0) + 10., (f64::from(y0) + f64::from(y1)) * 0.5);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert!(ui.view().src);
    assert_eq!(ui.view().activations, 0);

    ui.update_view(|view| view.rtl = true).unwrap();
    ui.click("Before").unwrap();
    ui.key("Tab").unwrap();
    focus(&ui, "src");
    ui.key("ArrowRight").unwrap();
    assert!(!ui.view().src);
    ui.key("ArrowLeft").unwrap();
    assert!(ui.view().src);
    ui.key("ArrowLeft").unwrap();
    focus(&ui, "main.go");
    ui.key("ArrowRight").unwrap();
    focus(&ui, "src");
}

#[test]
fn themed_tree_uses_the_same_semantic_expansion_commands() {
    #[derive(Default)]
    struct Styled {
        expanded: bool,
    }

    impl HostView for Styled {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            tree(cx, |cx| {
                tree_item(cx, "Library", false, Some(&mut self.expanded), 0, |cx| {
                    tree_item(cx, "Index", false, None, 1, |_| {});
                });
            });
        }
    }

    let mut ui = Tester::new(Styled::default(), 420, 330).unwrap();
    let library = ui.get_by_role(SemanticRole::TreeItem, "Library").unwrap();
    assert_eq!(library.states.set_size, Some(1));
    ui.execute(Command::SetExpanded {
        label: "Library".into(),
        expanded: true,
    })
    .unwrap();
    assert!(ui.view().expanded);
    let index = ui.get_by_role(SemanticRole::TreeItem, "Index").unwrap();
    assert_eq!(index.states.set_position, Some(2));
    assert_eq!(index.states.set_size, Some(2));
    ui.key("Tab").unwrap();
    ui.key("ArrowLeft").unwrap();
    assert!(!ui.view().expanded);
    assert!(ui.get_by_role(SemanticRole::TreeItem, "Index").is_err());
}
