use std::process::Command;

#[test]
fn help_does_not_need_a_workspace_or_cargo() {
    let output = Command::new(env!("CARGO_BIN_EXE_plico"))
        .arg("--help")
        .env("PLICO_CARGO", "/does/not/exist")
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for command in ["new", "dev", "fmt", "icons", "capture", "record"] {
        assert!(help.contains(&format!("  {command} ")), "{help}");
    }
}
#[test]
fn missing_cargo_is_reported() {
    let output = Command::new(env!("CARGO_BIN_EXE_plico"))
        .args(["dev", "--no-watch"])
        .env("PLICO_CARGO", "/does/not/exist")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr).unwrap().contains("plico:"));
}

#[cfg(unix)]
#[test]
fn path_wrapper_is_used_even_when_parent_cargo_injects_its_binary() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let root = tempfile::tempdir().unwrap();
    let wrapper = root.path().join("cargo");
    fs::write(&wrapper, "#!/bin/sh\necho wrapper-$1 >&2\nexit 1\n").unwrap();
    fs::set_permissions(wrapper, fs::Permissions::from_mode(0o755)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_plico"))
        .arg("dev")
        .env_remove("PLICO_CARGO")
        .env("CARGO", "/does/not/exist/toolchain/cargo")
        .env("PATH", root.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("wrapper-locate-project"));
}
