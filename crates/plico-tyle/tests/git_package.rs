//! This integration binary owns its working directory. Tyle's explicit fetch
//! command operates in the current directory, unlike its read-only loader.
#![cfg(all(feature = "packages", unix))]

use plico_tree::TreeTester;
use plico_tyle::{NativeComponents, ScriptView};
use std::{env, fs, path::Path, process::Command};

#[derive(Clone, tyle::Tyle)]
struct Model {
    saved: bool,
}

fn copy_package(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in from.read_dir().unwrap() {
        let entry = entry.unwrap();
        let dest = to.join(entry.file_name());
        let path = entry.path();
        if path.is_dir() {
            copy_package(&path, &dest);
        } else if path.extension().is_some_and(|ext| ext == "tyl") {
            fs::copy(path, dest).unwrap();
        }
    }
}

#[test]
fn git_consumer_compiles_offline_and_rejects_a_stale_lock() {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("plico");
    copy_package(Path::new("../../tyle/radix"), &repo.join("tyle/radix"));
    fs::copy("../../tyle.toml", repo.join("tyle.toml")).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&repo)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["commit", "-qm", "fixture"]);
    let rev = git(&["rev-parse", "HEAD"]);
    let app = temp.path().join("consumer");
    fs::create_dir(&app).unwrap();
    let manifest = format!(
        r#"[package]
name = "test.example/app"
[dependencies]
radix = {{ git = "file://{}", rev = "{rev}", package = "tyle/radix" }}
"#,
        repo.display()
    );
    fs::write(app.join("tyle.toml"), &manifest).unwrap();
    fs::write(
        app.join("main.tyl"),
        r#"
import "radix";
import "radix/forms";
import "radix/tokens";
pub fn view(model: Model) -> void {
    radix::card().show() {
        forms::checkbox("Notify", model.saved, "save").show();
        radix::button_size("Apply", "save", .Medium, .Solid).show();
        radix::secondary("Disabled", "ignore").disabled(true).show();
        radix::icon_button("+", "Add", "save").show();
        radix::toggle("Pinned", model.saved, "save").show();
        radix::text("Workspace", .Small).line_height(tokens::line_height(.Small)).show();
        if model.saved { radix::badge("Saved", .Success); }
    }
}
pub fn update(model: Model, action: str) -> Model {
    return Model { saved: action == "save" };
}
"#,
    )
    .unwrap();
    let controls = NativeComponents::default();
    let compile = || controls.compile_package::<Model>(&app, "");
    assert!(compile().is_err());
    let cwd = env::current_dir().unwrap();
    env::set_current_dir(&app).unwrap();
    let fetch = tyle_build::package::manage(&["fetch".into()]);
    env::set_current_dir(cwd).unwrap();
    fetch.unwrap();
    assert!(
        fs::read_to_string(app.join("tyle.lock"))
            .unwrap()
            .contains(&rev)
    );
    fs::rename(&repo, temp.path().join("unavailable")).unwrap();
    let module = compile().unwrap();
    fs::write(
        app.join("tyle.toml"),
        manifest.replace(&rev, &"a".repeat(40)),
    )
    .unwrap();
    assert!(compile().is_err());
    let view = ScriptView::from_module(module, Model { saved: false }, controls).unwrap();
    let mut tester = TreeTester::new(view);
    assert!(tester.find("Add").is_some());
    assert!(tester.find("Disabled").unwrap().disabled);
    tester.click("Apply");
    assert!(tester.has_text("Saved"));
}
