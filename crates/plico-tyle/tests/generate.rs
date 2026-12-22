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
