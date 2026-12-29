#[cfg(target_os = "windows")]
#[path = "../../../examples/support/window_counter.rs"]
mod counter;

#[cfg(target_os = "windows")]
fn main() -> Result<(), snafu::Whatever> {
    let options = plico_renderer::WindowOptions::titled("Plico Win32", 420, 240);
    let source = plico_tree::TreeSource::for_window(counter::Counter::default(), &options);
    plico_window_win32::run_source(source, options)
}
#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("This example requires Windows.");
}
