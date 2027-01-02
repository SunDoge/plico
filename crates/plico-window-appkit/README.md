# AppKit window driver

The default macOS desktop host uses this driver. Run the shell smoke test to
check native window handles, resize, hide and reopen, and worker wakeup while
all windows are hidden. It exits before GPU initialization.

```sh
cargo run --locked -p plico-shell --example appkit-host
```

To exercise the window layer without creating a GPU device or Metal surface,
run this on macOS from the repository root:

```sh
cargo run --locked -p plico-window-appkit --example appkit-events
```

Expect a blank native window. A worker wakes the main loop and requests a
resize from 640 × 360 to 720 × 400 points. Click to change the title, resize,
switch focus, scroll, compose text, and close. Inspect the terminal for metrics,
pointer events, preedit and commit events. Use disposable text: the probe logs
input. Its IME anchor is fixed near the top left. This is not an editor.

The counter uses AppKit directly, with the shared Plico window frame and
wgpu Metal renderer.
Run the standalone example from the repository root on a Mac.

```sh
cargo run --locked -p plico-window-appkit --example appkit-counter
```

Call `run_source` on the main thread for one window. It handles window
commands and reports unsupported effects to the source. For multiple windows,
own one `AppKitLoop` and drive it through `plico_window::Driver`. Do not run
a second application event loop in the same process.

## Verification

```sh
mise run test:rust -- -p plico-window-appkit -p plico-window --lib
cargo check --locked --profile ci -p plico-window-appkit --all-targets \
  --target aarch64-apple-darwin --target x86_64-apple-darwin
```

On macOS, check first presentation, live resize, moving between displays at
different scales, minimize and restore, full screen, and closing the last
window. Type Chinese and emoji in Name, check the candidate location, use
Command-A/C/V, then click Increment. Verify the count changes without losing
the name. These interactions require a running window server and Metal device.

The standalone counter bypasses shell services. Use the desktop host for
native menus, accessibility, dialogs, WebKit, and window backdrop materials.
The event probe does not verify Metal presentation or system drag negotiation.

## Native event delivery

Use `Driver::dispatch_with_hosts` when driving multiple rendered windows.
It lends the window hosts to AppKit only while pumping native events. Live
resize can present during tracking and text clients can answer synchronous
document queries. The event-only pump uses the caret and surrounding text
supplied to `poll_window`.

When Plico owns the application delegate, the shell routes Dock reopen and
open requests to the primary view via `on_reopen` and `on_open_urls`. File
URLs retain their escaping. Validate schemes and paths before opening them.
An embedding application with an existing delegate keeps ownership.

On macOS 14 and newer the frame clock follows the view. Earlier systems share
a CoreVideo display link per screen. Occlusion parks continuous animation.
Display reconfiguration and workspace wake invalidate the existing clock.

For full-size titlebars, forward the command returned by
`plico_ui::HeaderBar::show` and set its zoom to the application zoom.
The header reports its measured height in window points. AppKit retains
the native button sizes and spacing. The shell keeps the measured height
when it recreates a window. Fullscreen and system titlebars use native layout.

Run the main-thread probe to verify native button centers, hit targets,
resizing and switching back to system decorations on macOS:

```sh
cargo run --locked -p plico-window-appkit --example appkit-titlebar
```
