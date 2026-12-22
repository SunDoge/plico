# Deterministic application testing

`plico_renderer::testing` provides shared input commands, clipboard simulation
and native-menu helpers for any `FrameSource`. Use `plico_tree::TreeTester` for
Tree views with a virtual clock.

## Running a single test module

The Gallery page suite and the CLI integration suite each link once. Filter by
module name to run one file's tests from the workspace root.

```sh
bun tests/bun/process.ts -p gallery --test pages retained_node_editor::
bun tests/bun/process.ts -p plico-cli --test cli formatting::
```

For a named control, `ui.node_id(role, label)` and `ui.node_bounds(role, label)`
require a unique match in the exposed semantic tree. Use
`ui.semantics().node_by_role(role, label, Some(index))` for repeated labels.
`ui.activate(role, label)` takes the accessibility path. To test hit testing,
use `ui.click_point(x, y)` or `ui.dispatch_event(event)`. Each dispatch prepares
input and renders one frame. Use `ui.send_event(event)` for raw host input.

## Motion trajectories

Use `TreeTester::trace_motion` to observe layout, semantics, or paint at
exact clock offsets. Offsets are relative to the start of the call. Each sample
reports its absolute virtual time. Array-valued observations can use
`velocity_to` to compare the incoming and outgoing velocity across a handoff.

```rust,ignore
let before = ui.trace_motion(&[ms(92), ms(100)], panel_size);
ui.source.update(|view| view.select_third_pose());
ui.frame();
let after = ui.trace_motion(&[ms(0), ms(8), ms(160), ms(1800)], panel_size);
assert_eq!(before[1], after[0]);
let velocity = after[0].velocity_to(&after[1]).unwrap();
assert!(velocity[0] > 0.0);
```

For automatic regression checks, start the animation and render the target
declaration, then use `TreeTester::assert_motion`. The default budget permits
120 samples at 16 ms intervals, with zero layout runs and text requests or
cache misses. Set explicit limits when a transition intentionally changes
content. The returned samples describe deterministic work per frame, not
wall-clock latency or GPU time.

```rust,ignore
use plico_tree::testing::MotionBudget;

ui.assert_motion(MotionBudget { step: 20., ..Default::default() }, |ui| {
    ui.find("Hero").unwrap().bounds.map(f64::from)
});
```

The check fails on a missing animation, non-finite coordinates, a per-frame
budget violation or failure to settle. Return `[]` to check work alone.
Use an isolated view so unrelated looping animations cannot prevent settlement.

Spring-backed style updates retain each interpolated property's velocity across
interruptions. Explicit tweens retain their declared timing and easing. Test
position, velocity, stage order, and rest using the virtual clock. For first and
last frames, the desktop style trajectory test also compares the actual GPU
pixels at handoff and at rest.

```sh
cargo test --locked --profile ci -p plico-tree --test style_motion
cargo test --locked --profile ci -p gallery --lib trajectory_tests
cargo test --locked --profile ci -p plico-desktop --features wgpu --test style_trajectory -- --ignored
```

## Hardware GPU budgets

Use a timestamp-capable GPU and a consistent driver and power profile. Run
the ignored hardware tests serially to avoid competing submissions.

```sh
bun run test:rust -p gallery --test retained_liquid_showcase -- --ignored --nocapture --test-threads=1
```

The Liquid Glass test exercises the Options menu at 1280 × 720, verifies
the morph is active, discards six warm-up frames and checks the nearest-rank
P95 of 40 frames against 8.33 ms. The test prints the adapter, median, P95
and peak. A separate pixel comparison checks the handoff from a solid panel
to glass and the first frame of a mid-flight reversal.

For another workload use `Renderer::new_profiled` and `GpuFrameBudget::check`.
Submit one synchronous offscreen frame in the callback and return
`renderer.take_gpu_frame_ms()`. Reading twice without another completion
returns `None`. Missing timestamps fail the check. GPU times cover the root
encoder, excluding CPU layout, pixel readback and display presentation.
A passing GPU budget alone cannot establish a window's refresh rate.

## Run the test suites

Run these commands from the repository root with mise activated. Local development
and CI both select Bun from `mise.toml`.

```sh
mise install bun
bun install --frozen-lockfile
bun run test
```

The default suite runs the mainline Cargo workspace, core and desktop CI
profiles, recipe tests, and Gallery tests. The Bun runner starts Cargo for existing Rust assertions. This keeps
native library tests, renderer assertions, and build checks in the same entry
point as TypeScript component tests.

| Command | Coverage and requirements |
| --- | --- |
| `bun run test:rust -- -p <crate>` | Run a Cargo test selection with workspace defaults and fail if it executes zero tests |
| `bun run test:core` | Framework boundaries, renderer-independent Rust targets, and headless runtime interactions |
| `bun run test:desktop` | Native text, renderer, desktop widgets, Gallery navigation, and AccessKit |
| `bun run test:workspace` | Workspace unit, integration, and doc tests, excluding the optional LVGL and Bevy SDKs |
| `bun run test:recipes` | Type-checked recipe authoring and generation |
| `bun run test:gallery` | Build the native addon, then exercise registered previews and parameter matrices |
| `bun run test:gpu` | Renderer pixel tests and Gallery screenshots on a working wgpu adapter |
| `bun run build:gpu-tests` | Build the native GPU executables and the shared Gallery addon |
| `bun run test:quick` | Rerun recipes, Gallery behavior, and native and Gallery GPU checks without Cargo |
| `bun run test:native-ci` | Desktop and GPU checks together, sharing one native test build per feature set. Linux also runs the in-process Wayland compositor and window lifetime tests. Set `PLICO_TEST_WESTON=1` to exercise headless Weston with the same test executable |

To verify the current Wayland compositor and GPU, run this test in an unlocked session.
It briefly opens a small window, renders, resizes, and recreates it. Each step
requires new presentation feedback and checks the rendered pixels. Set
`PLICO_TEST_OUTPUT_SCALE` to also assert an expected scale.

```sh
bun run test:rust -p plico-window-wayland --lib current_session_presents_after_resize_and_recreation -- --ignored --nocapture
```
| `bun run test:wasm` | Build a `wasm32-unknown-unknown` guest and exercise it through the native host |
| `bun run test:android` | Host tests, both Android Rust targets, dependency boundaries, and JVM permission-mapping tests (Android SDK 35 and JDK required) |
| `bun run test:linux` | Native surfaces, isolated X11 clipboard ownership (requires Xvfb, xclip and GTK3 development headers), GPU regressions, and a live window; use `xvfb-run -a bun run test:linux` on a headless runner |
| `bun run test:macos` | Native text, Metal, and live windows; set `PLICO_MACOS_CHECK_MODE=cpu` for the CPU suite |
| `bun run test:windows` | MSVC build checks on Windows or with `cargo-xwin`, the Windows SDK, and LLVM |

The Linux and macOS native suites save stage logs and summaries under
`reports/`. CI selects the suites for each runner and installs their native
dependencies before executing them.

The combined Linux job builds desktop and GPU test executables together and Bun
runs the selected filters directly. The GStreamer suite uses a separate build
so the Gallery media component is still tested with its default desktop feature
disabled. The Gallery GPU addon is built once and reused by the typed Gallery tests.

For repeated local runs, use `bun run build:gpu-tests` once and then rerun
`bun run test:quick` against those binaries. Rebuild after Rust or feature
changes or after cleaning the target directory.

## Native GPU fixtures

Use `#[plico_test::gpu]` for tests that require a working wgpu adapter.
It registers a normal Rust test with an ignore reason, so the existing Bun
GPU selectors and `--ignored` still apply. A signature such as
`fn compare(mut partial: Renderer, mut full: Renderer)` creates a fresh
renderer for each argument in order. Keep setup in the body when timing,
device configuration, or the order of resource creation matters. Tests
that need additional capabilities can give a precise reason, for example
`#[plico_test::gpu("requires a working wgpu adapter and system fonts")]`.

## Tyle component tests

Run `bun run test:gallery:tyle` to build a standalone Rust test host and run
the [Tyle cases](../apps/gallery-tyle-tests/tests/). The host
depends directly on TreeTester and Tyle. It requires no Node addon. Each
`#[test]` gets a fresh VM and UI fixture. Returning false or trapping fails
the suite. The host loads every `.tyl` file in that directory at runtime, so
new cases and parameter combinations require no Rust rebuild. Register new
host operations with `#[tyle::export]` and the same explicit import list used
for both type checking and VM grants.

For a Rust-only invocation run `cargo run --locked --profile ci -p gallery-tyle-tests`.
The standalone suite owns the direct slider, switch, single-line and multiline
input, number and exact decimal fixtures, plus segmented controls, toggle groups,
scoped shortcuts, pointer cursors, calendars, sidebars and toolbars.
The [mobile tests](../apps/gallery-tyle-tests/tests/mobile-back.tyl) exercise
predictive back with `back_gesture(phase, progress)` and commit via
`system_back()`. Use `set_safe_area(top, right, bottom, left)` to change the
system insets while a drawer or sheet is open.
The number field matrix checks 128
three-step edit sequences against both the displayed draft and the model.
Use `mount_gallery()` for the full application or `mount_preview(slug)` for a
single example. The latter returns false on an unknown slug. `preview_names()`
lists registered slugs. Inspect semantic nodes with `control(role, label)` or
`controls_by_role(role)`. Use `labels_by_role(role)` when only the labels
are needed to avoid allocating full snapshots in the VM. Drive virtual time with `advance(ns)` (integer
nanoseconds) and `settle()` (at most 120 frames). See the
[preview tests](../apps/gallery-tyle-tests/tests/previews.tyl) for examples.

Run the [GPU suite](../apps/gallery-tyle-tests/gpu/) independently with
`cargo run --locked --profile ci -p gallery-tyle-tests --features gpu-tests`.
This runs the GPU directory only. The root `test:gallery:gpu:quick` script
also runs the remaining Bun GPU tests. Remove each old case after its Tyle
replacement passes. Keep the addon only for the remaining consumers.

## Bun component tests

Gallery's test addon exposes `TreeSession`, backed by the renderer-independent
`plico_tree::TreeTester`. The build
enables the addon's `bun-tests` Cargo feature and runs the napi-rs CLI. It
writes the native `.node`, JS loader, and `index.d.ts` to
`apps/gallery-bun-tests/generated/`. Rust exports annotated with `#[napi]`
define both the runtime API and the declarations.

After editing only TypeScript, reuse the existing addon.

```sh
bun run test:gallery:quick
bun run test:gallery:quick -t sidebar
```

The suite uses `bun test --check`. Run `bun run build:test-addon` when Rust or
the bindings change. The optional `gpu-tests` feature adds `ui.screenshot()`,
which returns premultiplied RGBA pixels and can save a PNG. Build and check it
with `bun run test:gallery:gpu`. The resulting addon also runs the ordinary
Gallery suite. Reuse it for screenshot assertions with
`bun run test:gallery:gpu:quick`.

```ts
import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";

test("select opens and closes", () => {
  const ui = mountRetainedPreview("select--long-labels");
  const channel = { role: "combobox", label: "Release channel" };
  ui.click(channel);
  expect(ui.control(channel).expanded).toBe(true);
  ui.key("Escape");
  expect(ui.control(channel).expanded).toBe(false);
});
```

Use `ui.click(target, ["shift"])` or `ui.clickAt(x, y, ["shift"])` to extend
a selection through the pointer input path. The optional modifier list applies
to that call. For a modified drag, pass it to `pressAt`, `movePointer` and
`releaseAt`. The `primary` modifier maps to Command on macOS and Control
elsewhere.

Use `ui.imePreedit("😀あ", { anchor: 3, head: 2 })` to send a marked string
with a directed selection. These offsets count UTF-16 units, like JavaScript
string indices. `ui.imeState()` returns the host's candidate-window caret,
committed surrounding text, selection and marked range, or `null` when no
client requests IME. Finish composition with `ui.imeCommit("字")`.

For a desktop or drawn context menu, `ui.menu()` lists the top-level
labels, with `"-"` for separators and `null` when closed.
`ui.chooseMenuItem(["Export", "PDF"])` follows a submenu and delivers the
selection to its owner. `ui.closeMenu()` dismisses without selecting.
The [menu tests](../apps/gallery-bun-tests/tests/context-menu-host.test.ts)
exercise both presentations.

Each Bun session has its own in-memory clipboard. Use `ui.setClipboard("text")`
to seed a paste and `ui.clipboard()` to inspect text copied by the app.
`ui.setClipboardData(data)` and `ui.clipboardData()` carry HTML, named MIME
byte arrays, RGBA pixels and file paths alongside plain text. Keyboard
shortcuts and native edit-menu commands share the session's clipboard.

Use `ui.controls()` to inspect the exposed tree in source order. For example,
`ui.controls("button").map(node => node.label)` gives the buttons available
inside the active modal. For [Tyle accessibility tests](../apps/gallery-tyle-tests/tests/accessibility.tyl),
`set_accessibility(true)` attaches the test screen reader. Existing content is
silent on attachment. `take_announcements()` drains explicit announcements, new
log entries and changed statuses. `take_alerts()` drains assertive alerts.
Both queues preserve frame order and can be read independently.

Each mount creates a fresh Rust view and virtual clock. In the Tyle GPU suite,
`screenshot(scale)` retains the latest premultiplied RGBA8 frame in Rust.
`pixels(x, y, width, height)` reads a physical rectangle. For example:

```tyle
#[test]
fn skeleton_matches_reference() -> bool {
    if !mount_preview("skeleton") { return false; }
    resize(280, 120);
    let _ = screenshot(1.0);
    golden_error("skeleton.png", true, 2, 1) == ""
}
```

Here a pixel differs when any channel differs by more than 2. At most one
pixel per thousand may differ. Pass true for a checked-in GPU reference or
false for the per-test scratch directory used by `write_png(name)`.
A mismatch saves the actual frame beside the reference as `*.got.png`.
See the [capture tests](../apps/gallery-tyle-tests/gpu/capture.tyl).

For an animation, trigger the action and use `checkFrames` to compare consecutive
samples. Frame zero captures the state immediately after the action. The first
failure reports the contract, frame number, elapsed virtual time, and original
assertion. The session stays at that frame for inspection or a screenshot.
A successful check returns the samples for further assertions. To test a long pause,
`ui.advance(32_000_000_000)` advances the clock by 32 seconds and samples once.
The Bun clock accepts nonnegative safe integer nanoseconds.

```ts
import { checkFrames } from "../support/frames";

checkFrames(
  ui,
  { contract: "sidebar collapse", frames: 36, frameNs: 8_333_333 },
  () => ui.control(heading).bounds.left,
  (before, after) => expect(after.value - before.value).toBeLessThanOrEqual(0.01),
);
```

## Rust tests

Use `TreeTester` for input, retained semantics and virtual time.

```rust,ignore
use plico_tree::{Size, TreeTester};
let mut ui = TreeTester::with_viewport(MyView::default(), Size::new(820., 480.));
ui.click_button("Increment");
assert_eq!(ui.view().count, 1);
ui.advance(std::time::Duration::from_millis(200));
let semantics = ui.semantics();
```

### Feedback while developing a desktop component

Express the reported failure as an observable rule before changing the implementation.
For a state transition, send the real input through `TreeTester` and assert both the
application value and its exposed control state. For a scrolling or animation
bug, advance virtual time with `TreeTester::advance` and assert the relationship
between consecutive semantic snapshots. Return a message with the measured values when it fails.
The driver reports the first failing frame and elapsed virtual time.

Write new Gallery interactions in Tyle under `apps/gallery-tyle-tests/tests`.
The headless driver loads each script at runtime. The remaining TypeScript
suites still need the native addon. Use `crates/plico-tree/tests` for runtime
contracts that inspect Rust internals.

```sh
bun run test:gallery:tyle
bun run build:test-addon
bun run test:gallery:quick -t 'alert dialog'
```

Mount a fresh session for each combination and set the failure context so
the driver can report the failing parameters.

```tyle
#[test]
fn calendar_tab_stop() -> bool {
    let days: Vec<u32> = [1, 31];
    for day in days {
        for rtl in [false, true] {
            failure_context("day=${day}, rtl=${rtl}");
            mount_calendar_keyboard(day, rtl);
            key("Tab");
            if !control("table", "January 2026").focused { return false; }
        }
    }
    true
}
```

### Remaining Bun helpers

For layout assertions, `widthOf`, `heightOf` and `centerOf` accept either a
control snapshot or bounds from `ui.placedTextBounds(...)`. To test whether a
caption or badge forwards a tap, use `tapCenter(ui, ui.placedTextBounds("12"))`.
It presses and releases at the same window coordinates. To inspect the
pressed state or move during a gesture, use the individual pointer methods.

For straight drags, import `drag` from `../support/interaction`.
`drag(ui, [x, y], [x, y - 80], { frames: 8, frameNs: 16_000_000 })` moves
10 logical pixels every 16 ms. The default is one pointer move at the current
virtual time. Add `holdNs` to pause at the destination and `beforeRelease` to
inspect the control while still pressed, after that pause. The caller controls
when to `settle()`. Pass `input: "touch"` to exercise primary touch routing
and `cancel: true` to simulate a canceled touch contact. For two-finger
input, pass a distinct contact ID and primary flag for each finger, as in
`ui.touchAt("down", x, y, 2, false)`. To exercise native gestures directly,
use `ui.pinch(delta)`, `ui.pan(dx, dy)`, `ui.rotate(degrees)`, or `ui.smartZoom()`
after moving the pointer over the target.

Number Input runs all 128 three-step edit sequences as separate Bun cases.
Calendar, date input, alert dialogs, segmented controls, toggle groups,
toolbar overflow, Sidebar, accessibility relations, pointer cursors, scoped
shortcuts, editable filenames, Component Kit, and workspace preferences also
run through the same addon. The Cargo workspace no longer builds separate test
targets for those migrated suites.

In the earlier Rust harness, a clean build of the keyboard interaction test took 9.70–9.84 s after moving
the Gallery theme fixture out of the runtime. Restoring its old dev-dependencies
on the same source took 19.55–19.56 s. Both runs used Linux x86-64, Rust 1.100,
the CI profile and 16 build jobs. The timings include executing the assertion.
Each trial used a fresh target and build directory, cached dependency sources,
offline Cargo and no compiler wrapper. Reversing the trial order gave the
second measurement. CI checks the runtime dependency graph to catch a desktop
or GPU dependency returning through a test fixture.

For a warm edit to a reader component, the targeted native test took 0.54 s
from saving the change to checking the new caption after clicking. Rebuilding
the desktop executable took 0.67 s for the same assertion, and rebuilding the
WASM guest and checking it in a fresh host took 0.71 s. Use the native test for
this loop. Use a resident WASM host when an edit needs to preserve a live session.
The fixture, build settings and repeatable probe are in the
[reader experiment](../benchmarks/wasm-ui/README.md#warm-edit-to-a-passing-interaction-assertion).

The Gallery sidebar test clicks the toggle, checks the content edge every 10 ms
in both directions, and checks total travel. Run just this contract while editing:

```sh
bun run test:rust -- -p gallery --test sidebar sidebar_moves_content
```

The Linux CI job runs the whole sidebar suite, including navigation and
cold-replay comparisons. Frame checks sample at the chosen interval. Use
renderer tests for pixels, clipping and shader output, and platform tests
for OS input or window behavior.

Commands serialize with Serde, for example:

```json
{"action":"click","role":"button","label":"Increment"}
```

Snapshot, click, focus, slider value, text input and key commands use the same
`dispatch` function as the existing headless development host. The driver has
no transport or external process dependency. It executes each command, builds
its resulting frame, and returns a semantic snapshot. It does not open a window
or initialize a GPU. Normal applications do not instantiate the driver.

Targets use exposed semantic roles and labels. Missing and ambiguous targets
are errors; repeated labels in click/focus commands require a zero-based `occurrence`. Disabled actions
are rejected. Declaration errors surface directly. Set explicit focus before a
keyboard test rather than assuming an OS restored focus in a particular way.
Key commands represent key-down events with no modifiers. Use typed
`UiEvent` sequences for more specialized input. The test driver advances the
virtual clock explicitly.

For GPU pixel assertions and offline screenshots, the native `wgpu` feature
provides a high-level capture helper. It owns the `Scene`/`TextContext` setup,
uses retained frames when available, and performs a bounded number of settle
passes before reading premultiplied RGBA or writing a PNG:

```rust,ignore
let mut source = plico_tree::TreeSource::new(MyView::default());
let frame = plico_desktop::capture(
    &mut source,
    plico_desktop::CaptureOptions::new(800, 600),
)?;
assert_eq!(frame.rgba().len(), 800 * 600 * 4);
frame.write_png("preview.png")?;
```

The settle limit prevents a source that continuously requests another pass from
capturing forever. It is not a general timeout for application background jobs;
wait for those through the application's own polling/snapshot contract first.

Linux CI runs offscreen pixel tests on Mesa Lavapipe. The assertions read the
checkbox rim at fractional scale, rounded clips and Gaussian shadows directly
from RGBA. To run the same tests on a machine with a Vulkan adapter:

```sh
WGPU_BACKEND=vulkan bun run test:gpu
```

OS input translation, swapchain presentation and platform-specific font
appearance are covered by platform smoke tests when the runner provides the
required system facilities. The Windows CI job checks compilation and runs
headless Gallery interactions.

For JSON fixture state, scripted commands and virtual-time screenshots, use [scenario previews](preview.md). Native hot reload has been removed; tests drive statically linked views.

Pointer commands use window-logical coordinates: `{"action":"pointer_move","x":675,"y":480}`
and `{"action":"pointer_leave"}`. They travel through the runtime's normal pointer event path,
including hover and `Ui::pointer_position()`, without moving the OS cursor.
Invalid non-finite coordinates from Rust callers return `Error::PointerPosition`.

The runtime redeclares on pointer movement only when the current UI declaration reads
`ui.pointer_position()`. Removing that read restores idle behavior for otherwise unchanged views.

## Native audio output

Run `cargo run -p plico-audio --features output --example play-tone` to play a
half-second 440 Hz tone on the default desktop device. On Debian or Ubuntu the
feature requires `pkg-config` and `libasound2-dev`. The default crate build
keeps decoding and mixing independent of the system audio libraries.

For a silent Linux device test, run the following in a shell. ALSA's null PCM
executes the real output callback while the test checks that player position
advances, stays fixed after stopping, and advances again after reopening.

```sh
alsa_config=$(mktemp)
printf 'pcm.!default { type null }\n' > "$alsa_config"
ALSA_CONFIG_PATH="$alsa_config" bun run test:rust -p plico-audio --features output --test output -- --ignored
unlink "$alsa_config"
```

### Linux screen-reader announcements

The desktop Gallery accepts the same component slugs as `mountRetainedPreview`.
Open an individual variant with `cargo run -p gallery -- --component alert--activity-log`.
The following optional test listens for actual AT-SPI announcement events on a
private D-Bus session. It requires Xvfb, the AT-SPI registry, Python GI with
Atspi 2.0, and a working GPU driver or software Vulkan renderer.

```sh
cargo build --locked --profile ci -p gallery --bin gallery
xvfb-run -a dbus-run-session -- env -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 \
  /usr/bin/python3 scripts/check-atspi-announcements.py target/ci/gallery
```

### Linux XIM pointer placement

The desktop check starts Fcitx5 with an isolated Pinyin profile. It types
`nihao`, clicks the start of the editor during composition and verifies
through AT-SPI that the next keystroke precedes the committed candidate
(`X你好`). Install Fcitx5 with the Pinyin and XIM addons, xdotool and the
dependencies for the AT-SPI check above. Build Gallery, then run

```sh
xvfb-run -a dbus-run-session -- env -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 \
  /usr/bin/python3 scripts/check-xim-preedit.py target/ci/gallery
```

With the same Gallery executable and isolated AT-SPI session, run
`scripts/check-atspi-context-menu.py` in place of `scripts/check-atspi-announcements.py`
to exercise the separate Linux menu window. It opens a submenu, checks that
the disabled command exposes zero actions, dismisses each level with Escape,
and selects two commands across successive opens. AccessKit's AT-SPI adapter currently also reports the
disabled menu item as enabled and sensitive.

Use `scripts/check-atspi-scroll-bounds.py` with the same runner to check
scrolling geometry. It sends an AT-SPI scroll action to an offscreen label,
then queries the moved labels' bounds and verifies the visible hit target.
