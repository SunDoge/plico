//! Share the CLI binary and diagnostics across isolated temporary workspaces.
use std::process::{Command, Output};

mod app_directory;
mod commands;
mod formatting;
mod icons;

// The generated fixture refers to crate::SvgAsset.
use icons::SvgAsset;

fn plico() -> Command {
    Command::new(env!("CARGO_BIN_EXE_plico"))
}

#[track_caller]
fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "CLI exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
