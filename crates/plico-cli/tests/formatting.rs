//! Exercise the installed CLI with real Cargo metadata and rustfmt, without GUI dependencies.
use std::{fs, process::Command};
const SOURCE: &str = r#"#[component]
#[rustfmt::skip]
fn view(cx: &mut UiContext) {
    column(cx)
      .gap(8) + |cx| {
        text(cx,"hello");
    };
}
fn ordinary( ) {let n=1;}
"#;
fn fixture() -> tempfile::TempDir {
    let directory = tempfile::Builder::new()
        .prefix("plico formatter ")
        .tempdir()
        .unwrap();
    fs::create_dir(directory.path().join("src")).unwrap();
    fs::write(
        directory.path().join("Cargo.toml"),
        "[package]\nname='formatter-fixture'\nversion='0.1.0'\nedition='2024'\n",
    )
    .unwrap();
    fs::write(directory.path().join("src/lib.rs"), SOURCE).unwrap();
    directory
}
fn command(directory: &tempfile::TempDir) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_plico"));
    command.arg("-C").arg(directory.path()).arg("fmt");
    command
}
#[test]
fn check_is_read_only_write_is_idempotent_and_explicit_paths_work() {
    let directory = fixture();
    let path = directory.path().join("src/lib.rs");
    let output = command(&directory).arg("--check").output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("would format"));
    assert_eq!(fs::read_to_string(&path).unwrap(), SOURCE);
    let output = command(&directory)
        .args(["--width", "80", "src/lib.rs"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let once = fs::read_to_string(&path).unwrap();
    assert!(once.contains("column(cx).gap(8) + |cx| {"));
    assert!(
        command(&directory)
            .args(["--check", "src/lib.rs"])
            .status()
            .unwrap()
            .success()
    );
    assert!(command(&directory).status().unwrap().success());
    assert_eq!(fs::read_to_string(&path).unwrap(), once);
}
#[test]
fn failure_in_another_file_leaves_every_file_untouched() {
    let directory = fixture();
    fs::write(directory.path().join("src/z_invalid.rs"), "fn invalid( {").unwrap();
    let output = command(&directory).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid Rust"));
    assert_eq!(
        fs::read_to_string(directory.path().join("src/lib.rs")).unwrap(),
        SOURCE
    );
    assert_eq!(
        fs::read_to_string(directory.path().join("src/z_invalid.rs")).unwrap(),
        "fn invalid( {"
    );
}
#[test]
fn package_selection_and_rustfmt_configuration_are_respected() {
    let directory = fixture();
    fs::write(directory.path().join("rustfmt.toml"), "hard_tabs = true\n").unwrap();
    let output = command(&directory)
        .args(["-p", "formatter-fixture"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let source = fs::read_to_string(directory.path().join("src/lib.rs")).unwrap();
    assert!(source.contains("\tlet n = 1;"));
    assert!(
        command(&directory)
            .args(["--check", "-p", "formatter-fixture"])
            .status()
            .unwrap()
            .success()
    );
    let output = command(&directory)
        .args(["-p", "missing"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no workspace package"));
}

#[test]
fn wgsl_is_discovered_with_rust_and_check_is_read_only() {
    let directory = fixture();
    let shaders = directory.path().join("assets/shaders");
    fs::create_dir_all(&shaders).unwrap();
    let path = shaders.join("test.wgsl");
    let shader = "// Keep this comment.\nfn  shade( x:f32)->f32{return x+1.0;}";
    fs::write(&path, shader).unwrap();
    let output = command(&directory).arg("--check").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("test.wgsl"));
    assert_eq!(fs::read_to_string(&path).unwrap(), shader);
    let output = command(&directory)
        .args(["-p", "formatter-fixture"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let once = fs::read_to_string(&path).unwrap();
    assert!(once.contains("// Keep this comment."));
    assert!(once.contains("fn shade(x: f32) -> f32"), "{once}");
    assert!(once.ends_with('\n'));
    assert!(
        command(&directory)
            .arg("--check")
            .status()
            .unwrap()
            .success()
    );
    assert!(
        command(&directory)
            .arg("assets/shaders/test.wgsl")
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(fs::read_to_string(path).unwrap(), once);
}

#[test]
fn invalid_wgsl_prevents_writes_to_rust_and_other_shaders() {
    let directory = fixture();
    let path = directory.path().join("src/broken.wgsl");
    let invalid = "fn broken( {";
    fs::write(&path, invalid).unwrap();
    let output = command(&directory).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("WGSL syntax error"));
    assert_eq!(fs::read_to_string(path).unwrap(), invalid);
    assert_eq!(
        fs::read_to_string(directory.path().join("src/lib.rs")).unwrap(),
        SOURCE
    );
}

#[test]
fn owned_view_format_is_stable_at_the_cli_boundary() {
    let directory = fixture();
    let path = directory.path().join("src/lib.rs");
    let original = r#"#[rustfmt::skip]
fn draw(ui: &mut plico_tree::Ui<'_>) {
    column()
        .gap(8.)
        .show(ui, |content| {
            // Apply to the whole row.
            row().padding(10.).show(content, |row_ui| {
                text("标题").show(row_ui);
            });
        });
}
"#;
    fs::write(&path, original).unwrap();

    let format = |check: bool| {
        let mut cli = command(&directory);
        cli.args(["--width", "68", "src/lib.rs"]);
        if check {
            cli.arg("--check");
        }
        cli.output().unwrap()
    };
    assert_eq!(format(true).status.code(), Some(1));
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    let output = format(false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let formatted = fs::read_to_string(&path).unwrap();
    assert!(formatted.contains("column().gap(8.).show(ui, |content| {"));
    assert!(formatted.contains("        // Apply to the whole row."));
    assert!(formatted.contains("            text(\"标题\").show(row_ui);"));
    assert!(format(true).status.success());
    assert!(format(false).status.success());
    assert_eq!(fs::read_to_string(&path).unwrap(), formatted);
}

#[test]
#[cfg(unix)]
fn batch_resolves_the_proxy_once_and_preserves_overrides() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = fixture();
    let root = dir.path();
    let tools = root.join("tools");
    fs::create_dir(&tools).unwrap();
    for name in ["rustup", "direct", "custom"] {
        let path = tools.join(name);
        fs::write(
            &path,
            r#"#!/bin/sh
case "$1" in
    which) echo probe >> "$LOG"; echo "$TOOLS/direct" ;;
    --version) echo same ;;
    *) echo "${0##*/}" >> "$LOG"; cat ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    symlink("rustup", tools.join("rustfmt")).unwrap();
    let nested = root.join("src/nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("rust-toolchain.toml"), "").unwrap();
    fs::write(nested.join("sub.rs"), "fn sub() {}\n").unwrap();
    for name in ["lib", "a", "b", "c"] {
        fs::write(root.join(format!("src/{name}.rs")), "fn f() {}\n").unwrap();
    }
    let log = root.join("calls");
    let path = std::env::join_paths(
        std::iter::once(tools.clone())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let mut cmd = command(&dir);
    cmd.env_remove("RUSTFMT")
        .env("PATH", path)
        .env("TOOLS", &tools)
        .env("LOG", &log)
        .arg("--check");
    assert!(cmd.status().unwrap().success());
    let calls = fs::read_to_string(&log).unwrap();
    assert_eq!(calls.lines().filter(|&s| s == "probe").count(), 1);
    assert_eq!(calls.lines().filter(|&s| s == "direct").count(), 4);
    assert_eq!(calls.lines().filter(|&s| s == "rustfmt").count(), 1);
    fs::write(&log, "").unwrap();
    assert!(
        cmd.env("RUSTFMT", tools.join("custom"))
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(fs::read_to_string(log).unwrap(), "custom\n".repeat(5));
}
