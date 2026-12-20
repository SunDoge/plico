//! Independent container and sample checks for exported videos.
use std::{path::Path, process::Command};

#[track_caller]
fn stdout(command: &mut Command) -> Vec<u8> {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[track_caller]
pub fn probe(path: &Path, options: &[&str], entries: &str, format: &str) -> String {
    let bytes = stdout(
        Command::new("ffprobe")
            .args(["-v", "error"])
            .args(options)
            .args(["-show_entries", entries, "-of", format])
            .arg(path),
    );
    String::from_utf8(bytes).unwrap()
}

#[track_caller]
pub fn decode(path: &Path, input: &[&str], output: &[&str]) -> Vec<u8> {
    stdout(
        Command::new("ffmpeg")
            .args(["-v", "error"])
            .args(input)
            .arg("-i")
            .arg(path)
            .args(output),
    )
}
