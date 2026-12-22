#![cfg(all(feature = "compiler", feature = "bytecode"))]

use plico_tree::TreeTester;
use plico_tyle::{FrameScript, NativeComponents, ScriptView, load_bytecode};

#[derive(Clone, tyle::Tyle)]
struct Counter {
    count: i64,
}

#[test]
fn packed_views_rebind_named_types_and_handle_input() {
    let module = NativeComponents::default()
        .compile_module::<Counter>(include_str!("../examples/counter.tyl"))
        .unwrap();
    let bytes = module.to_bytecode().unwrap();
    let loaded = load_bytecode(&bytes).unwrap();
    assert_ne!(
        module.registry().lookup("Counter"),
        loaded.registry().lookup("Counter")
    );
    assert_eq!(loaded.to_bytecode().unwrap(), bytes);
    let view = ScriptView::from_module(loaded, Counter { count: 0 }, Default::default()).unwrap();
    let mut ui = TreeTester::new(view);
    ui.click("Add");
    assert!(ui.has_text("Count: 1"));
    assert_eq!(ui.view().state().count, 1);
    assert!(ui.view().error().is_none());
}

#[test]
fn packed_frames_yield_and_reject_damaged_images() {
    let module = FrameScript::compile_module(include_str!("../examples/animation.tyl")).unwrap();
    let mut bytes = module.to_bytecode().unwrap();
    let mut ui = TreeTester::new(FrameScript::from_module(load_bytecode(&bytes).unwrap()).unwrap());
    assert!(ui.has_text("Frame 0"));
    ui.advance(std::time::Duration::from_millis(20));
    assert!(ui.has_text("Frame 1"));
    assert!(load_bytecode(&bytes[..bytes.len() - 1]).is_err());
    bytes.push(0);
    assert!(load_bytecode(&bytes).is_err());
    bytes[0] = 0;
    bytes.pop();
    assert!(load_bytecode(&bytes).is_err());
}

#[plico_tyle::tyle_widget]
fn counter_label(ui: &mut plico_tree::Ui, #[host] visits: &mut i64, prefix: &str) {
    *visits += 1;
    plico_tree::prelude::text(format!("{prefix} {visits}")).show(ui);
}

#[test]
fn packed_native_widget_uses_the_runtime_host_resource() {
    let mut build = NativeComponents::default();
    counter_label::register(&mut build, 99).unwrap();
    let module = build
        .compile_module::<Counter>(
            r#"
        pub fn view(state: Counter) -> void { counter_label("Visits").show(); }
        pub fn update(state: Counter, action: str) -> Counter { return state; }
    "#,
        )
        .unwrap();
    let loaded = load_bytecode(&module.to_bytecode().unwrap()).unwrap();
    let mut runtime = NativeComponents::default();
    counter_label::register(&mut runtime, 0).unwrap();
    let view = ScriptView::from_module(loaded, Counter { count: 0 }, runtime).unwrap();
    let ui = TreeTester::new(view);
    assert!(ui.has_text("Visits 1"));
}
