#![cfg(feature = "compiler")]

use plico_tree::{Size, TreeTester, prelude::*};
use plico_tyle::{NativeComponents, ScriptView};

#[derive(Clone, tyle::Tyle)]
struct Model {
    count: i64,
}

#[derive(tyle::Tyle)]
struct Badge {
    label: String,
    value: i64,
}

const SCRIPT: &str = r#"
pub fn view(state: Model) -> void {
    badge(Badge { label: "Add", value: state.count }).key("counter").show();
    text("Total ${state.count}").show();
}
pub fn update(state: Model, action: str) -> Model {
    if action == "add" { return Model { count: state.count + 1 }; }
    return state;
}
"#;

fn components() -> NativeComponents {
    let mut components = NativeComponents::default();
    let mut clicks = 0;
    components
        .register("badge", move |ui, props: &Badge| {
            let clicked = button(&props.label).show(ui).clicked();
            if clicked {
                clicks += 1;
            }
            text(format!("Rust {} / {clicks}", props.value)).show(ui);
            clicked.then(|| "add".into())
        })
        .unwrap();
    components
}

struct Panel(ScriptView<Model>);
impl TreeView for Panel {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            text("Host").show(ui);
            self.0.component().show(ui);
        });
    }
}

#[test]
fn native_script_native_round_trip_and_reload_keep_host_resources_and_focus() {
    let view = components().compile(SCRIPT, Model { count: 0 }).unwrap();
    let mut tester = TreeTester::new(Panel(view));
    assert!(tester.has_text("Host"));
    tester.click("Add");
    assert!(tester.has_text("Rust 1 / 1"));
    assert!(tester.has_text("Total 1"));
    tester.press_key("Tab");
    let id = tester.find("Add").unwrap().id;
    assert_eq!(tester.semantics().focus, Some(id));
    let changed = SCRIPT
        .replace("Total", "Updated")
        .replace("badge(Badge", "text(\"New\").show(); badge(Badge");
    tester
        .source
        .update(|panel| panel.0.reload(&changed).unwrap());
    tester.frame();
    assert!(tester.has_text("Updated 1"));
    assert_eq!(tester.find("Add").unwrap().id, id);
    assert_eq!(tester.semantics().focus, Some(id));
    tester.press_key("Enter");
    assert!(tester.has_text("Rust 2 / 2"));
    tester
        .source
        .update(|panel| panel.0.set_state(Model { count: 17 }).unwrap());
    tester.frame();
    assert!(tester.has_text("Rust 17 / 2"));
}

#[test]
fn invalid_scripts_never_replace_the_working_component() {
    let mut view = components().compile(SCRIPT, Model { count: 4 }).unwrap();
    for source in [
        SCRIPT.replace("state.count }", "\"wrong\" }"),
        SCRIPT
            .replace("badge(Badge", "for i in 0..2 { badge(Badge")
            .replacen(".show();", ".show(); }", 1),
        SCRIPT.replace("badge(Badge", "unknown(Badge"),
    ] {
        assert!(view.reload(&source).is_err());
    }
    let mut tester = TreeTester::with_viewport(Panel(view), Size::new(400., 300.));
    tester.click("Add");
    assert!(tester.has_text("Rust 5 / 1"));
}

#[test]
fn independent_script_sites_and_automatic_native_keys() {
    struct Pair(ScriptView<Model>, ScriptView<Model>);
    impl TreeView for Pair {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.0.component().show(ui);
            self.1.component().show(ui);
        }
    }
    let script = SCRIPT.replace(".key(\"counter\")", "").replace(
        "text(\"Total",
        "badge(Badge { label: \"Next\", value: state.count }).show(); text(\"Total",
    );
    let first = components().compile(&script, Model { count: 0 }).unwrap();
    let second = components()
        .compile(&script.replace("Next", "Other"), Model { count: 10 })
        .unwrap();
    let mut tester = TreeTester::new(Pair(first, second));
    tester.click("Other");
    assert!(tester.has_text("Total 0"));
    assert!(tester.has_text("Total 11"));
}

#[test]
fn host_controls_snapshots_and_receives_script_and_native_actions_without_update() {
    #[derive(tyle::Tyle)]
    struct Snapshot {
        title: String,
    }
    struct Host {
        panel: plico_tyle::ScriptPanel<Snapshot>,
        actions: Vec<String>,
    }
    impl TreeView for Host {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.actions.extend(self.panel.component().show(ui));
        }
    }

    let source = r#"
        pub fn view(snapshot: Snapshot) -> void {
            column().show() {
                button(snapshot.title, "select").show();
                badge(Badge { label: "Add", value: 0 }).show();
            };
        }
    "#;
    let snapshot = |title: &str| Snapshot {
        title: title.into(),
    };
    let panel = components().panel(source, snapshot("Local")).unwrap();
    let mut tester = TreeTester::new(Host {
        panel,
        actions: Vec::new(),
    });
    tester.click("Local");
    tester.click("Add");
    assert_eq!(tester.view().actions, ["select", "add"]);
    tester
        .source
        .update(|host| host.panel.set_snapshot(snapshot("Remote")).unwrap());
    tester.frame();
    assert!(tester.find("Local").is_none());
    tester.click("Remote");
    assert_eq!(tester.view().actions, ["select", "add", "select"]);
    tester.source.update(|host| {
        assert!(host.panel.reload("broken", snapshot("Invalid")).is_err());
        host.panel
            .reload(&source.replace("select", "switch"), snapshot("Reloaded"))
            .unwrap();
    });
    tester.frame();
    tester.click("Reloaded");
    assert_eq!(tester.view().actions.last().unwrap(), "switch");
}

#[test]
fn multiple_native_actions_commit_once_in_declaration_order() {
    let mut registry = NativeComponents::default();
    for name in ["first", "second"] {
        let mut sent = false;
        registry
            .register(name, move |_, value: &i64| {
                if std::mem::replace(&mut sent, true) {
                    return None;
                }
                Some(value.to_string())
            })
            .unwrap();
    }
    let script = r#"
        pub fn view(state: Model) -> void {
            if state.count == 1 {
                for i in 0..2 { text("Uncommitted intermediate state").show(); }
            }
            first(1).show();
            second(2).show();
            text("Total ${state.count}").show();
        }
        pub fn update(state: Model, action: str) -> Model {
            if action == "1" { return Model { count: 1 }; }
            return Model { count: state.count + 2 };
        }
    "#;
    let view = registry.compile(script, Model { count: 0 }).unwrap();
    let mut tester = TreeTester::new(view);
    tester.frame();
    assert!(tester.view().error().is_none());
    assert!(tester.has_text("Total 3"));
}

#[test]
fn native_props_refresh_between_cached_siblings() {
    let source = r#"
        pub fn view(state: Model) -> void {
            column().show() {
                memo(0) { text("Before ${state.count}").show(); };
                memo(0) {
                    badge(Badge { label: "Add", value: state.count }).show();
                };
                memo(0) { text("After ${state.count}").show(); };
            };
        }
        pub fn update(state: Model, action: str) -> Model {
            return Model { count: state.count + 1 };
        }
    "#;
    let view = components().compile(source, Model { count: 0 }).unwrap();
    let mut tester = TreeTester::new(Panel(view));
    tester.click("Add");
    assert!(tester.has_text("Before 0"));
    assert!(tester.has_text("Rust 1 / 1"));
    assert!(tester.has_text("After 0"));
}

#[plico_tyle::tyle_widget(name = "taskButton")]
fn task_button(ui: &mut Ui, label: &str, enabled: bool) -> Option<String> {
    button(label)
        .disabled(!enabled)
        .show(ui)
        .clicked()
        .then(|| "clicked".into())
}

#[plico_tyle::tyle_widget]
fn headline(ui: &mut Ui) {
    text("Title").show(ui);
}

#[test]
fn generated_constructor_is_typed_opt_in_and_composable_in_tyle() {
    let mut components = NativeComponents::default();
    task_button::register(&mut components).unwrap();
    assert!(task_button::register(&mut components).is_err());
    headline::register(&mut components).unwrap();
    let sdk = components.sdk::<Model>().unwrap();
    assert!(sdk.contains("fn taskButton(label: str, enabled: bool)"));
    assert!(
        !NativeComponents::default()
            .sdk::<Model>()
            .unwrap()
            .contains("taskButton")
    );
    let source = r#"
        fn actions(enabled: bool) -> void {
            headline().show();
            row().show() {
                taskButton("More", enabled).show();
                taskButton("Reset", false).show();
            };
        }
        pub fn view(state: Model) -> void { actions(state.count > 0); }
        pub fn update(state: Model, event: str) -> Model {
            return Model { count: state.count + 1 };
        }
    "#;
    assert!(
        components
            .compile_module::<Model>(&source.replace("enabled).show", "42).show"))
            .is_err()
    );
    let view = components.compile(source, Model { count: 1 }).unwrap();
    let mut tester = TreeTester::new(Panel(view));
    assert!(tester.has_text("Title"));
    tester.click("More");
    assert_eq!(tester.view().0.state().count, 2);
    assert!(tester.view().0.error().is_none());
}

#[test]
fn progress_bindings_are_independent_and_reject_duplicate_registration() {
    let sdk = |components: &NativeComponents| components.sdk::<Model>().unwrap();
    let empty = sdk(&NativeComponents::default());
    assert!(!empty.contains("fn progress_bar("));
    assert!(!empty.contains("fn progress_ring("));
    let bar = NativeComponents::default().with_progress_bar().unwrap();
    assert!(sdk(&bar).contains("fn progress_bar("));
    assert!(!sdk(&bar).contains("fn progress_ring("));
    assert!(bar.with_progress_bar().is_err());
    let ring = NativeComponents::default().with_progress_ring().unwrap();
    assert!(sdk(&ring).contains("fn progress_ring("));
    assert!(!sdk(&ring).contains("fn progress_bar("));
    assert!(ring.with_progress_ring().is_err());
}

#[cfg(feature = "bytecode")]
#[test]
fn progress_bindings_round_trip_through_bytecode() {
    use plico_renderer::SemanticRole::ProgressBar;
    let source = r#"
        pub fn view(state: Model) -> void {
            column().show() {
                progress_bar("Files", 0.25, 255, 255).show();
                progress_ring("Quota", 0.75, 40.0, 4.0, 255, 255).show();
            }
        }
        pub fn update(state: Model, action: str) -> Model { return state; }
    "#;
    let bindings = || {
        NativeComponents::default()
            .with_progress_bar()
            .unwrap()
            .with_progress_ring()
            .unwrap()
    };
    let module = bindings().compile_module::<Model>(source).unwrap();
    let module = plico_tyle::load_bytecode(&module.to_bytecode().unwrap()).unwrap();
    let view = ScriptView::from_module(module, Model { count: 0 }, bindings()).unwrap();
    let tester = TreeTester::new(view);
    assert_ne!(
        tester.node_id(ProgressBar, "Files"),
        tester.node_id(ProgressBar, "Quota")
    );
    let [x, y, r, b] = tester.node_bounds(ProgressBar, "Quota");
    assert_eq!((r - x, b - y), (40., 40.));
}
