#![cfg(all(feature = "packages", feature = "bytecode"))]

use plico_tyle::build_package;
use std::{fs, path::Path};

#[derive(tyle::Tyle, Default)]
struct Model {
    visible: bool,
}

fn project(source: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("tyle.toml"),
        "[package]\nname = \"example.com/test\"\n",
    )
    .unwrap();
    fs::write(dir.path().join("main.tyl"), source).unwrap();
    dir
}

fn generated(root: &Path, entries: &[&str]) -> String {
    let built = build_package::<Model>(root, "", entries).unwrap();
    built.package().panel(Model { visible: true }).unwrap();
    built.write(root, "demo").unwrap();
    fs::read_to_string(root.join("demo.bindings.rs")).unwrap()
}

#[test]
fn selection_includes_conditional_calls_and_only_requested_entries() {
    let dir = project(
        r#"
pub fn view(state: Model) -> void {
    if state.visible { range_input("Amount", 0.5, 0.0, 1.0, 0.1, "change").show(); }
}
pub fn debug() -> void {
    progress_bar("Loading", 0.5, 0, 0).show();
}
"#,
    );
    let root = dir.path();
    assert_eq!(
        generated(root, &["view"]),
        "&[\n    PlicoNative::with_slider,\n]\n"
    );
    let both = generated(root, &["view", "debug"]);
    assert!(both.contains("with_progress_bar"));
    assert!(both.contains("with_slider"));
    assert!(build_package::<Model>(root, "", &[]).is_err());
    assert!(build_package::<Model>(root, "", &["missing"]).is_err());
}

#[test]
fn basic_widgets_do_not_link_optional_factories() {
    let dir = project(r#"pub fn view(state: Model) -> void { text("Hi").show(); }"#);
    assert_eq!(generated(dir.path(), &["view"]), "&[\n]\n");
}

#[test]
fn untrusted_imports_cannot_inject_registration_code() {
    let dir = project(
        "import fn unexpected() -> void; pub fn view(state: Model) -> void { unexpected(); }",
    );
    let error = build_package::<Model>(dir.path(), "", &["view"])
        .err()
        .unwrap();
    assert!(
        error
            .to_string()
            .contains("unmapped UI host import: unexpected"),
        "{error}"
    );
}

#[test]
fn editor_sdk_checks_builders_and_native_controls_without_granting_them() {
    let sdk = plico_tyle::builtin_sdk::<Model>().unwrap();
    let view = r#"
pub fn view(model: Model) -> void {
    column().gap(8.0).show() {
        button("Apply", "apply").disabled(!model.visible).show();
        range_input("Amount", 0.5, 0.0, 1.0, 0.1, "change").show();
    }
}
"#;
    // The pinned compiler counts generated functions before pruning. Typecheck
    // every overload in partitions, keeping the exercised methods in both.
    for controls in [false, true] {
        let part = sdk
            .lines()
            .filter(|line| {
                !line.contains("with_property(self.spec,")
                    || line.contains("fn gap(")
                    || line.contains("fn disabled(")
                    || ["Input", "Button", "Text", "Toggle"]
                        .iter()
                        .any(|kind| line.contains(&format!("-> {kind}Builder")))
                        == controls
            })
            .collect::<Vec<_>>()
            .join("\n");
        tyle::Module::compile(format!("{part}\n{view}")).unwrap();
        let invalid = view.replace("gap(8.0)", "gap(true)");
        assert!(tyle::Module::compile(format!("{part}\n{invalid}")).is_err());
    }

    let dir = project(view);
    assert_eq!(
        generated(dir.path(), &["view"]),
        "&[\n    PlicoNative::with_slider,\n]\n"
    );
}

#[test]
fn packed_vectors_and_assets_keep_only_reachable_factories() {
    let dir = project(
        r#"
pub fn view(state: Model) -> void {
    let ops=Vec<DrawOp>().push(DrawOp::Move(0.0,0.0)).push(DrawOp::Line(10.0,10.0)).push(DrawOp::Stroke{rgba:255,width:2.0});
    canvas(32.0,32.0,ops).show();
    if state.visible { icon("home",16.0,255).show(); }
}
"#,
    );
    let code = generated(dir.path(), &["view"]);
    assert_eq!(
        code,
        "&[\n    PlicoNative::with_icon,\n    PlicoNative::with_canvas,\n]\n"
    );
}

#[test]
fn named_subtrees_only_link_the_slot_dispatcher() {
    let dir = project(r#"pub fn view(state: Model) -> void { host_slot("editor").show(); }"#);
    assert_eq!(
        generated(dir.path(), &["view"]),
        "&[\n    PlicoNative::with_host_slot,\n]\n"
    );
}

#[test]
fn controlled_input_only_registers_native_editing() {
    let dir = project(
        r#"pub fn view(state: Model) -> void {
        text_input("Find", "", "filter:").width_full().search(true).on_submit("find").show();
    }"#,
    );
    assert_eq!(
        generated(dir.path(), &["view"]),
        "&[\n    PlicoNative::with_text_input,\n]\n"
    );
}

#[test]
fn all_shared_rust_box_setters_are_available_on_each_styled_builder() {
    let sdk = plico_tyle::builtin_sdk::<Model>().unwrap();
    let (_, setters) = include_str!("../../plico-tree/src/style.rs")
        .split_once("macro_rules! impl_box_style_methods {")
        .unwrap();
    // Inspect the public expansion arm only. Internal @bound adds a native
    // shader program setter exclusively to builders that store a bound program.
    let methods: Vec<_> = setters
        .lines()
        .skip_while(|line| !line.starts_with("    ($"))
        .take_while(|line| *line != "    };")
        .filter_map(|line| {
            let line = line.trim();
            let line = line.strip_prefix("pub fn ").unwrap_or(line);
            let (method, _) = line.split_once('(')?;
            (!method.is_empty() && method.bytes().all(|b| b == b'_' || b.is_ascii_lowercase()))
                .then_some(method)
        })
        .collect();
    assert!(methods.contains(&"corner_smoothing") && methods.contains(&"padding_edges"));
    assert!(methods.contains(&"material") && methods.contains(&"absolute_insets"));
    assert!(!methods.contains(&"bound_material"));
    for target in ["Layout", "Grid", "Scroll", "Box", "Button", "Input"] {
        let body = sdk
            .split(&format!("impl {target}Builder {{"))
            .skip(1)
            .map(|block| block.split_once("\n}").unwrap().0)
            .collect::<Vec<_>>()
            .join("\n");
        // The square shorthand is shared with Svg through a separate macro arm.
        assert!(body.contains("fn square("));
        for method in &methods {
            assert!(
                body.contains(&format!("fn {method}(")),
                "{target} lacks {method}"
            );
        }
    }
}

#[test]
fn nested_picture_types_are_shared_by_the_selected_adapters() {
    let dir = project(
        r#"
pub fn view(state: Model) -> void {
    let style = PictureStyle {
        width: 24.0, height: 24.0, radius: 4.0, fit: .ScaleDown,
        x: 0.5, y: 0.5, grayscale: !state.visible,
    };
    bitmap("logo", "Logo", style).show();
    image("cover", "Cover", style, true).show();
    net_image("remote", "Remote", DownloadStyle {
        width: 40.0, height: 40.0, radius: 0.0, fit: .Cover,
        placeholder: 255, max_side: 128, no_fade: true,
    }).show();
}
"#,
    );
    assert_eq!(
        generated(dir.path(), &["view"]),
        "&[\n    PlicoNative::with_image,\n    PlicoNative::with_bitmap,\n    PlicoNative::with_net_image,\n]\n"
    );
}
