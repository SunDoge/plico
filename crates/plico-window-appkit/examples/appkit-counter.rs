#[cfg(target_os = "macos")]
#[path = "../../../examples/support/window_counter.rs"]
mod counter;

#[cfg(target_os = "macos")]
fn main() -> Result<(), snafu::Whatever> {
    let options = plico_renderer::WindowOptions::titled("Plico AppKit", 420, 240);
    let source = plico_tree::TreeSource::for_window(counter::Counter::default(), &options);
    plico_window_appkit::run_source(source, options)
}
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This example requires macOS.");
}
