//! Run Rune scripts against live Gallery component previews.
use plico_script::Runner;
use snafu::{ResultExt, Snafu};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(usage_rs::Cli)]
#[usage(
    bin = "gallery-script-test",
    about = "Run a deterministic Rune UI test"
)]
struct Options {
    #[usage(long)]
    script: PathBuf,
}

#[derive(Debug, Snafu)]
enum Error {
    #[snafu(display("could not read Rune script {path}: {source}", path = path.display()))]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(transparent)]
    Script { source: plico_script::Error },
}

#[path = "../scripts/fixtures.rs"]
mod fixtures;

fn run() -> Result<(), Error> {
    let Options { script } = Options::parse();
    let source = std::fs::read_to_string(&script).context(ReadSnafu { path: &script })?;
    pollster::block_on(Runner::new()?.run(&script.to_string_lossy(), &source))?;
    println!("Passed {}", script.display());
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
