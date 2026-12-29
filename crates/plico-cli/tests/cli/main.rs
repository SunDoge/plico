//! Share the CLI binary and diagnostics across isolated temporary workspaces.
use std::process::{Command, Output};

mod app_directory;
mod commands;
mod formatting;
mod icons;

// Compile the generated fixture with the real constant type and macro.
#[path = "../../../plico/src/asset/svg.rs"]
mod svg;
use svg::SvgAsset;

fn plico() -> Command {
    Command::new(env!("CARGO_BIN_EXE_plico"))
}

trait RunCommand {
    fn run_ok(&mut self) -> Output;
    fn run_err(&mut self) -> Output;
    fn fails_with(&mut self, message: &str);
    fn exits_with(&mut self, code: i32) -> Output;
}

impl RunCommand for Command {
    #[track_caller]
    fn run_ok(&mut self) -> Output {
        self.exits_with(0)
    }

    #[track_caller]
    fn run_err(&mut self) -> Output {
        let output = self.output().unwrap();
        assert!(!output.status.success(), "{self:?} unexpectedly succeeded");
        output
    }

    #[track_caller]
    fn fails_with(&mut self, message: &str) {
        let output = self.run_err();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "expected {message:?} in {stderr}");
    }

    #[track_caller]
    fn exits_with(&mut self, code: i32) -> Output {
        let output = self.output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(code),
            "{self:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }
}
