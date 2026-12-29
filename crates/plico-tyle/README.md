# Plico + Tyle

An experimental typed script host for building Plico interfaces.

```sh
cargo run -p plico-tyle --features desktop --example counter
cargo run -p plico-tyle --features desktop --example animation
cargo run -p plico-tyle --features desktop,watch --example hybrid
mise run test:rust -- -p plico-tyle --features watch
```

## Rust and Tyle in the same view

Use `ScriptPanel` for a Rust-owned application. The script only exports
`pub fn view(snapshot: Snapshot) -> void`. Derive `tyle::Tyle` on the Rust
snapshot and call `ScriptPanel::compile(source, snapshot)` once. Publish
changes with `set_snapshot` and schedule a rebuild. In a Rust
`#[component]` function, collect the actions in declaration order.

```rust
column().show(ui, |ui| {
    text("Sessions").show(ui);
    for action in self.sidebar.component().show(ui) {
        self.handle(action);
    }
});
```

This consumes each snapshot once. Ordinary Rust rebuilds replay the stored
declarations without invoking the VM. Keep connections and terminal buffers
on the Rust side. `panel.reload(source, snapshot)` replaces the script only
after its new declarations validate.

## Optional native indicators

Register only the primitives needed by the view. Each method adds one
constructor to this registry. Duplicate names return a registration error.

```rust,ignore
let view = NativeComponents::default()
    .with_progress_bar()?
    .with_progress_ring()?
    .compile(source, state)?
    .with_theme(theme);
```

Tyle calls `progress_bar(label, fraction, fill, track).show()` or
`progress_ring(label, fraction, size, stroke, fill, track).show()`.
Both use packed 0xRRGGBBAA colors and an accessible label. Ring dimensions
are logical pixels. Use fractions from 0 to 1 or a negative fraction for
an indeterminate bar. Register the same primitives when loading bytecode.
The root theme survives reloads. Inline scripts inherit the host UI theme.

## Composing controls

Start with a Tyle function when the existing primitives cover the interaction.
For example, [counterActions](examples/hybrid.tyl) combines ordinary buttons
with a native control. Its layout and actions can be edited in a running view.

For a new native primitive, declare the owned arguments and renderer together.
The caller depends on `tyle` for its derive. The registration is local to one
registry. Register the same controls when loading bytecode.

```rust
#[plico_tyle::tyle_widget]
fn reset(ui: &mut Ui, label: &str, enabled: bool) -> Option<String> {
    button(label).disabled(!enabled).show(ui)
        .clicked().then(|| "reset".into())
}

let mut components = NativeComponents::default();
reset::register(&mut components)?;
```

```tyle
reset("Reset", state.count != 0).show();
```

The Rust function remains directly callable. The attribute already performs
`#[component]` site tracking. Use a non-generic free function with `&mut Ui`
first, returning `()` or `Option<String>`. Borrow strings as `&str` and
structured props as `&T` to avoid cloning during replay. By-value arguments
require `Clone`. Use `#[tyle_widget(name = "taskButton")]` for a script alias.

Mark Rust-only resources with `#[host]` on an `&T` or `&mut T` parameter.
Pass the owned resource to `register` after the registry, in parameter order.
Each registration owns its resources and shares them across its instances.
They never appear in the script signature.

Use `components.sdk::<Counter>()?` to export the generated types, constructors
and methods for editor tooling. Use `register` directly for a pre-existing
props struct. Build a Rust-owned panel with `components.panel(source, snapshot)`
or a script-owned view with `components.compile(source, state)`.

Only owned props enter the declaration buffer. The callback runs on the UI
thread every time its node is declared and can capture non-Send resources.
A callback is shared by all instances of that registration. Use keyed Rust
state for per-instance data. Only emit actions on events.

Keep decoders, frame clocks and image storage in Rust. In the
[media test](tests/media.rs), a Tyle component selects a cover by a typed
identifier and composes it with a Rust video player. Advancing the native
clock updates the frame without publishing a new script snapshot. The test
uses decoded frames and a JPEG. It does not require a codec backend.

## Reload while editing

Run the [hybrid example](examples/hybrid.rs), click Add, then edit the
label in [hybrid.tyl](examples/hybrid.tyl). The count survives and the
Rust Reset button remains usable. The optional `watch` feature provides
`LiveScript` for `ScriptView`. A file event wakes the host, which compiles
the new source synchronously in `poll_updates`. Forward that method and
`set_wake_callback` when embedding it. Check `reload_error()` for failures.
A bad edit leaves the previous module, state and controls active.

For multi-file projects, enable `packages,watch` and call
`LiveScript::open_package(root, entry, imports, state, components)`. Pass
the entry directory and additional local source directories relative to
`root`, as in the [Radix example](examples/radix/main.rs). The watcher
monitors these directories recursively and watches the project manifest
and lockfile. It recompiles the package on save using the original native
registrations. Each watcher keeps a Tyle syntax cache and the generated SDK.
Edits that use the same builder methods skip the separate import discovery
pass. A changed method set or a failed compile triggers full discovery.
Type checking and bytecode generation still run on every save.
`LiveScript::syntax_cache_hits()` counts reused syntax files in the last
package compilation, including virtual SDK files and imports parsed during
discovery. Changes to Rust state types and grants still require a rebuild.

For manual reload use `ScriptView::reload` and request a host rebuild.
Call-site IDs can change on recompilation. Use a stable nonempty
`.key("terminal")` on a native component to preserve its identity when
editing surrounding code under the same retained parent. A changed parent
may remount the subtree.

## Script-owned state

The [counter script](examples/counter.tyl) supplies a `view` and an `update` function. The Rust host defines the state type with `#[derive(tyle::Tyle)]` and passes its initial value to `ScriptView::compile`. The host validates the function signatures, compiles the script once, and renders its declarations using the normal `TreeView` implementation. Clicking a button calls the script's update function and then rebuilds its declaration. If either step fails, the previous valid state and UI remain live.

The prelude covers rows, columns, grids, boxes, scroll containers, text, buttons, switches, checkboxes, spacers and dividers. Layout builders accept the same fluent style names as their Rust counterparts and use trailing closures for content:

```tyle
column().padding(16.0).gap(12.0).show() {
    text("Count: ${state.count}").font_size(28.0).show();
    row().gap(8.0).show() {
        button("Subtract", "subtract").ghost().show();
        button("Add", "add").primary().show();
    };
};
```

The VM reports the full instruction call path when a widget is declared. Plico uses it to retain identity across conditional branches and repeated invocations of helper functions. Only repeated declarations at one call site, such as list items, need explicit business keys:

```tyle
for item in items.iter() {
    keyed("${item.id}") {
        text(item.name).show();
    };
}
```

`ScriptView::dispatch_batch` applies several state transitions in order and declares the final UI once. Plico publishes the resulting tree as a single update; repeated updates can be grouped without dependency tracking. The declaration buffer is host-owned so temporary VM values need not survive until the end of the frame.

For script-driven animation, use `FrameScript` and a persistent Tyle task:

```tyle
pub fn animate() -> void {
    let mut frame = 0;
    loop {
        column().show() {
            text("Frame ${frame}").show();
            text("Time ${frame_time():.3}").show();
        };
        frame = frame + 1;
        raf();
    }
}
```

Each `raf()` commits a complete declaration, and the task resumes on the next distinct Plico frame timestamp. An ordinary `yield` or expired instruction slice does not submit a partial frame. A frame interrupted by time slicing keeps its original clock sample. The host resets the task's fuel allowance at each RAF boundary. The current `FrameScript` is an animation host without interactive event dispatch or manual network requests; `ScriptView` remains the controlled application API.

Call paths are stable within a compiled module. Async services and script-defined application state types are future work. Widget-specific builders check which styling methods are available at compile time.

Both `ScriptView` and `FrameScript` enable Tyle’s incremental GC with automatic collection. The compiler and VM are dependencies of this experimental crate. Applications that only use Rust widgets do not need to link them. Cargo fetches the Tyle revision pinned in the workspace `Cargo.toml` from GitHub. The same lockfile is used locally and in CI.

## Combining script updates with host data

Use `ScriptView::component_with` when a script action changes a filter or
page and Rust holds the underlying records. The reducer sees the result of
the full action batch and can fill the snapshot before the view runs once.

```rust
let records = &self.records;
let effect = self.view.component_with(|state| {
    state.rows = records.page(state.page);
    state.pending_request.take()
}).show(ui);
if let Some(request) = effect.flatten() {
    self.start(request);
}
```

No action means no reducer or script execution. A failed declaration keeps
the previous UI and state and discards the effect. Check `view.error()` for
failures. Start external work only after the effect is returned. Use
`dispatch_batch_with` for the same transaction outside a UI declaration.

## Reusing script declarations

Use `memo(revision)` for a block whose output usually survives state changes.
The i64 revision must change whenever any input affecting labels, styles,
enabled state, child order or action strings changes. For example, use a
listing generation for immutable file records and keep mutable status text
outside the memo.

```tyle
for item in state.rows.iter() {
    keyed(item.action) {
        memo(state.revision) {
            button(item.title, item.action).show();
        };
    };
}
```

The host matches by call site, parent and keyed scopes in the previous
successful declaration. A hit skips the script body, including side effects,
and attaches the frozen fragment by its roots. The retained tree still processes visible widgets and input. Keep the
body pure. Removing the block for a frame or reloading the module drops the
entry. Nested declarations share the outer revision. Blocks containing
native extensions run again because their props are owned by the host.
For frequently replaced content, prefer ordinary declarations to avoid
recording a new cache entry every time.

## Fixed-height lists

Use one direct child per row. Wrap multiple controls for a single item in
a row or column. The arguments are item height and viewport height in DIP.

```tyle
memo(state.revision) {
    each(32.0, 256.0) {
        for item in state.rows.iter() {
            keyed(item.action) { button(item.title, item.action).show(); };
        }
    };
};
```

The Rust `each` widget mounts the visible rows plus overscan. Scrolling
within this declaration needs no VM call. On a cache miss the VM still
declares every row, and the 4,096-node limit includes cached nodes.
For larger collections, pass a bounded page from the host. Put the memo
around the list to share a single root when the revision stays unchanged.

## Precompiled UI (experimental)

The default `compiler` feature supports source development and reloads. A build
tool with `compiler,bytecode` can use
`components.compile_module::<State>(source)?.to_bytecode()?` or
`FrameScript::compile_module(source)?.to_bytecode()?`. Package that output
with a matching VM. Use `default-features = false, features = ["bytecode"]`
for the application's `plico-tyle` dependency and `default-features = false`
for its direct `tyle` dependency. Add `desktop` if needed. Check the final
dependency tree for feature unification, especially `watch` and `signals`.

Load with `plico_tyle::load_bytecode(include_bytes!("view.tyb"))?` and pass
the module to `ScriptView::from_module(module, state, components)`,
`ScriptPanel::from_module`, or `FrameScript::from_module`. The loader rebuilds
the type registry and verifies the logical instructions before dispatch.
Use trusted build artifacts only. Repack when the VM, schemas or UI bindings
change. See [the release experiment](../../experiments/tyle-release).

## Experimental dependency inference

Run `cargo run --locked --release -p plico-tyle --example ir_memo` with
the pinned Tyle release. The probe builds a two-label view once
without a memo, then inspects verified register IR for the calculation
behind the second label. It generates a second view with a memo only
when it finds a single direct i64 snapshot field and recognizes every
operation. Calls, multiple fields and unknown instructions fall back
to normal execution. This is specific to the generated label template.
It does not rewrite arbitrary scripts or change the default host.

Each case alternates four paired runs of 60 warmup and 600 timed frames.
The first label changes every frame. The second computes a checksum
over one or 2,048 terms. Its input changes every 1, 10, 100 or 1,000
frames. CSV timings include VM snapshot submission and the headless
TreeTester frame. Compilation, label checks, GPU work and display waits
are excluded. Both labels are checked against a Rust reference each
frame. Compare the P95 as well as the median, since cache misses still
pay for the full calculation.

## Git packages and native containers

Enable `packages` for locked, multi-file Tyle projects. See the [Radix package and settings example](../../tyle/README.md) for imports, Git pins, offline compilation and bytecode-only deployments.

`NativeComponents::register_container` adds a scoped native host. The Rust callback receives typed props and a retained child renderer. Invoke it at most once in the desired UI scope, or skip it when the panel is closed. Child actions are collected before the host's dismissal action. The callback runs outside the VM, so a native popup can manage focus, clipping and positioning while Tyle supplies the entire body.

### Editor prelude

Build the Tyle CLI with its optional `bindgen` feature. From the Plico root,
export a checked single-file SDK for the sample model and all built-in controls:

```sh
cargo build --locked --profile ci -p plico-tyle --features packages,bytecode --example ui_sdk
tyle bindgen sdk target/ci/examples/ui_sdk -o target/plico-ui.tyl
tyle bindgen sdk target/ci/examples/ui_sdk -o target/plico-ui.tyl --check
```

For an application, print `plico_tyle::builtin_sdk::<YourModel>()?` from a
trusted build tool when passed `--tyle-sdk`. The generated prelude is for
single-file editor completion and type checking. Keep using `build_package`
for application builds so only reachable native controls are installed.

### Builder properties

[The Rust property enum](src/content/properties.rs) defines the VM schema,
parameter types, allowed builders, value checks and native setters together.
The enum-level `#[builder(...)]` lists the targets for shared box styles.
A variant can replace that list or add just a check. For example,
`#[builder(Text, Button, check = (1..=1000).contains(value))] Weight(u16)`
generates `.weight(value: u16)` for those two builders and checks the range
even when the VM receives a raw declaration. Checks borrow `value` for tuple
variants or the declared fields for named variants. Use `#[apply(...)]` for
a different Rust setter or a value conversion. Append new variants to preserve
the order and repack bytecode after schema changes. VM-only builds retain the
validation and setter dispatch without the source generator.

The editor prelude includes every setter. Application builds first collect
identifier names from the script and its imported packages. All overloads of a
referenced setter remain available for Tyle type checking. Comments and strings
can retain extra candidates at this stage. After type checking, inspect prunes
unreachable functions and selects optional native factories. This keeps small
projects usable with earlier Tyle compilers that count generated functions
before pruning. To check the full editor file at once, use a Tyle compiler
without the old 512-function limit. The version pinned in the workspace `Cargo.toml`
still has that limit. A full prelude is not a runtime grant.

### Composing controls

`row()` and `column()` return `LayoutBuilder`. Use `GridBuilder` for grid helpers
and `ScrollBuilder` for scroll helpers. A custom button uses the same label,
action and keyboard semantics as a plain button.

```tyle
button("Open folder", "open").height(40.0).width_full()
    .on_hover("enter", "leave").on_focus("focus", "blur")
    .on_press("down", "up").on_secondary_click("menu").show_children() {
        icon("folder", 18.0, 0x2266ffff).show();
        text("Open folder").ellipsis(true).show();
    };
```

Use `.live_pose(x, y, scale, motion)` and `.live_opacity(alpha, motion)` on
layout containers. The first declaration initializes the tracks. Subsequent
targets use the host clock and respect reduced motion. Intermediate frames do
not re-enter the VM. `UiAnimation` accepts `Smooth`, `Snappy`, `Bouncy`, a
`Tween` with milliseconds and easing, or a `Spring` with milliseconds and bounce.

### Native grants

For single-file hosts, install the needed `NativeComponents::with_*` factories
before compilation. Package builds use `build_package` to select them.

- Provide `Rc<UiAssets>` with `ui.provide`. Asset names resolve inside that
  host's maps. Missing assets reserve their requested size. The host supplies
  image bytes, downloads, SVG documents and trusted shaders. Scripts cannot
  load a URL or submit shader source through these names.
- `image(asset, label, style, transition)`, `bitmap(asset, label, style)`
  and `svg(asset, label, style, effect)` share `PictureStyle`. The x and y
  factors position the artwork inside the available space. SVG rotation uses
  degrees. The host clock drives spin and content transitions. For downloaded
  images, `net_image(asset, label, style)` takes a `DownloadStyle` with the
  placeholder color, retained pixel limit and fade policy.
- `shader_with(asset, width, height, values, options)` takes packed values and
  a vector of `ShaderOption`. A named `Param` accepts one to four components.
  `Transition` targets a packed index. Use `Time`, `Animated`, `Paused`,
  `Pointer` and `Outset` to control presentation. For progressive blur use
  `scroll_edge(ScrollEdgeOptions { ... })` with a side, size, radius and tint.
- `canvas(width, height, ops)` retains a vector of `DrawOp` values. Move, Line,
  Quad, Cubic and Close accumulate a path. Fill and Stroke consume it. Rect
  and Arc draw independently. Colors are packed RGBA and arc angles use radians.
- Provide `Rc<UiHost>` to grant named shortcut groups or a request handler.
  `shortcuts(group, prefix)` registers a single group per enclosing container
  and emits the prefix plus the zero-based binding index. Button
  `.on_activate(UiCommand::Copy("text"))` sends a request only on activation.
  The host decides how to handle window and clipboard requests. Paste requests
  carry no clipboard contents. Keep passwords and native handles in Rust.
- `.on_scroll(prefix)` emits the prefix followed by the new offset in logical
  pixels. `drag_area(DragOptions { ... })` emits its prefix followed by
  `phase,dx,dy,started,clicked` with phase move, release or cancel.
- `environment(prefix)` emits its prefix and
  `width,height,dark,reduced,maximized,fullscreen,occluded,top,right,bottom,left`
  on first mount and when this snapshot changes during a declaration.
- `host_slot("editor").show()` mounts a subtree granted through
  `ui.provide(Rc::clone(&slots), ...)` with `UiSlots`. Register a closure in
  `slots.0` that renders the native control and returns an optional action.
  For password fields capture a secret Rust `TextBuffer` in the closure and
  return only a fixed action on submit. Unknown names render nothing. Scripts
  control slot placement and may repeat slots, so restrict grants accordingly.

### Editing and observation

`with_text_input()` grants the controlled plain-text builder. Keep the value in
the application state. Each edit emits the prefix followed by the entire new
value. Update the value before the next declaration. Submission and navigation
are independent actions. The navigation suffix is one of `previous`, `next`,
`page_up`, `page_down`, `cancel`, or `empty_backspace`.

```tyle
text_input("Find", state.query, "query:")
    .width_full().height(36.0).placeholder("Search")
    .search(true).ime_enabled(true).on_navigation("move:")
    .on_submit("find").show();
```

- Layouts support `.on_hover_within(entered, left)` for the entire subtree
  and `.on_in_view(amount, margin, entered, left)` for clipped visibility.
  Amount is the fraction of area from 0 to 1. Positive `UiEdges` margins
  allow preloading and negative margins inset the visibility threshold.
- Layouts, buttons and text accept `.on_layout(prefix)`. The action contains
  the prefix and `x,y,width,height` in window coordinates. Observations use
  committed bounds and dispatch once per change. Avoid feedback loops where
  the observed dimensions continually change the measured element.
- `.reveal_in_scroll(true)` reveals a layout, button or text node through its
  scroll ancestors. Use `.request_focus(true)` on buttons and inputs when
  focus should move. Reset these flags when the request has been handled.

### Rich content and interaction

Text accepts `.spans(...)`, `.highlights(...)` and `.inline_links(...)`.
Each range uses a UTF-8 byte offset and an exclusive end. Invalid ranges
fail before mounting. Activating a link emits its declared action. The host
decides whether to open a URL.

```tyle
let style = PictureStyle {
    width: 24.0, height: 24.0, radius: 4.0, fit: .Contain,
    x: 0.5, y: 0.5, grayscale: false,
};
svg("mark", "Logo", style, VectorEffect {
    rotation: 0.0, spin_ms: 0, tint: .None, transition: true,
}).show();
```

- Layout `.on_pointer(prefix)` reports window coordinates as `x,y` while
  the pointer is over the subtree and `leave` when it exits. Prefer hover
  actions when the position inside the subtree does not matter.
- Layout `.on_navigation(prefix)` uses the container's scoped shortcuts for
  unhandled ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Home, End, PageUp and
  PageDown keys. It does not capture typed characters.
- Scroll `.on_viewport(prefix)` reports `offset,max,moved_back` initially and
  as the offset or range changes. The first declaration may precede layout.
  `.on_pull_to_refresh(action)` fires when the gesture commits.

### Local drag and drop

Use `drag_drop_scope(DragScope { enabled: true }).show() { ... }` around
`drag_source(DragItem { id: 42, width: 100.0, height: 60.0 })` and
`drop_target(DropZone { prefix: "folder:", width: 180.0, height: 90.0 })`.
Both take a trailing body after `.show()`. The target emits `folder:enter,42`,
`folder:leave,42` or `folder:drop,42`. Each scope isolates its integer payloads.
No file access or system drag capability is granted.
