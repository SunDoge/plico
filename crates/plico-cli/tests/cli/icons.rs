use super::RunCommand;
use std::{fs, path::Path, process::Command};

pub(super) struct SvgAsset(&'static str);

impl SvgAsset {
    const fn new(xml: &'static str) -> Self {
        Self(xml)
    }
}

#[allow(dead_code)]
mod fixtures {
    include!("../../../plico/src/icons.rs");
}

fn cli(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = super::plico();
    cmd.current_dir(dir)
        .env("PLICO_CARGO", "/not-a-cargo-binary")
        .args(args);
    cmd
}
fn add(dir: &Path, name: &str) -> Command {
    cli(dir, &["icons", "add", name, "--source", "source"])
}

fn fixture() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    fs::create_dir_all(dir.join("source/icons")).unwrap();
    for (name, asset) in [("check", fixtures::CHECK), ("x", fixtures::X)] {
        fs::write(dir.join(format!("source/icons/{name}.svg")), asset.0).unwrap();
    }
    fs::write(
        dir.join("source/LICENSE"),
        include_bytes!("../../../plico/assets/lucide/LICENSE"),
    )
    .unwrap();
    root
}

#[test]
fn add_merges_deterministically_and_check_works_without_cargo_or_source_cache() {
    let dir = fixture();
    let output_options = ["--output", "my app/icons.rs", "--rust-crate", "plico"];
    let add_from_source = |name| {
        let mut cmd = add(dir.path(), name);
        cmd.args(output_options);
        cmd
    };
    add_from_source("lucide:check").run_ok();
    let output = dir.path().join("my app/icons.rs");
    assert!(
        fs::read_to_string(&output)
            .unwrap()
            .contains("SvgAsset::new(")
    );
    add_from_source("lucide:x").run_ok();
    let before = fs::read(&output).unwrap();
    let rust = String::from_utf8(before.clone()).unwrap();
    assert!(rust.contains("pub const CHECK: SvgAsset = lucide_svg!("));
    assert!(rust.contains("pub const X: SvgAsset = lucide_svg!("));
    assert!(!rust.contains("pub const SAVE:"));
    let manifest = dir.path().join("my app/icons.rs.json");
    let metadata = fs::read(&manifest).unwrap();
    fs::remove_dir_all(dir.path().join("source")).unwrap();
    cli(dir.path(), &["icons", "add", "lucide:x"])
        .args(output_options)
        .run_ok();
    assert_eq!(fs::read(&output).unwrap(), before);
    assert_eq!(fs::read(&manifest).unwrap(), metadata);
    let mut check = cli(
        dir.path(),
        &["icons", "check", "--output", "my app/icons.rs"],
    );
    check.run_ok();
    fs::write(&output, rust.replace("<svg", "<bad")).unwrap();
    check.run_err();
    add_from_source("lucide:check").run_err();
}

#[test]
fn invalid_names_bad_hash_and_handwritten_output_are_not_written() {
    let dir = fixture();
    for name in [
        "lucide:../../check",
        "other:check",
        "lucide:not-a-real-plico-icon",
    ] {
        add(dir.path(), name).run_err();
        assert!(!dir.path().join("src/icons.rs").exists());
    }
    fs::write(dir.path().join("source/icons/check.svg"), "corrupt").unwrap();
    add(dir.path(), "lucide:check").run_err();
    assert!(!dir.path().join("src/icons.rs").exists());
    fs::create_dir(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/icons.rs"), "// handwritten\n").unwrap();
    add(dir.path(), "lucide:x").run_err();
    assert_eq!(
        fs::read_to_string(dir.path().join("src/icons.rs")).unwrap(),
        "// handwritten\n"
    );
}

#[test]
fn license_and_manifest_tampering_is_detected() {
    let dir = fixture();
    add(dir.path(), "lucide:check").run_ok();
    let license = dir.path().join("src/icons.rs.LICENSE");
    let original = fs::read(&license).unwrap();
    fs::write(&license, "bad license").unwrap();
    cli(dir.path(), &["icons", "check"]).run_err();
    fs::write(license, original).unwrap();
    let manifest = dir.path().join("src/icons.rs.json");
    let mut data: serde_json::Value =
        serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
    data["commit"] = "different pin".into();
    fs::write(manifest, serde_json::to_vec(&data).unwrap()).unwrap();
    cli(dir.path(), &["icons", "check"]).run_err();
}
