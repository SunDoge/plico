# Standalone AppKit driver

The counter uses AppKit directly, with the shared Plico window frame and
wgpu Metal renderer. The normal macOS desktop entry point still uses Winit.
Run the standalone example from the repository root on a Mac.

```sh
cargo run --locked -p plico-window-appkit --example appkit-counter
```

Call `run_source` on the main thread for one window. It handles window
commands and reports unsupported effects to the source. For multiple windows,
own one `AppKitLoop` and drive it through `plico_window::Driver`. Do not run
a second application event loop in the same process.

## Checks before enabling the backend

```sh
bun tests/bun/process.ts -p plico-window-appkit -p plico-window --lib
cargo check --locked --profile ci -p plico-window-appkit --all-targets \
  --target aarch64-apple-darwin --target x86_64-apple-darwin
```

On macOS, check first presentation, live resize, moving between displays at
different scales, minimize and restore, full screen, and closing the last
window. Type Chinese and emoji in Name, check the candidate location, use
Command-A/C/V, then click Increment. Verify the count changes without losing
the name. These interactions require a running window server and Metal device.

This driver is experimental. Native menu integration, modal sheets, drag and
drop, accessibility, system backdrop materials, and IME replacement of
arbitrary document ranges remain outside this standalone example.
