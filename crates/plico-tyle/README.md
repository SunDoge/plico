# Plico + Tyle

An experimental typed script host for building Plico interfaces.

```sh
anvix repo edit tyle
cargo run -p plico-tyle --features desktop --example counter
cargo run -p plico-tyle --features desktop --example animation
cargo run -p plico-tyle --features desktop,watch --example hybrid
bun run test:rust -p plico-tyle --features watch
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

Use `NativeComponents` to expose additional Rust components to either
`components.panel(source, snapshot)` or `components.compile(source, state)`.
The latter runs the script's own update function. The registry generates
typed constructors, key setters and show methods at compile time.

```rust
#[derive(tyle::Tyle)]
struct Reset {
    label: String,
    enabled: bool,
}

let mut components = NativeComponents::default();
components.register("reset", |ui, props: &Reset| {
    button(&props.label).disabled(!props.enabled).show(ui)
        .clicked().then(|| "reset".into())
})?;
```

```tyle
reset(Reset { label: "Reset", enabled: state.count != 0 }).show();
```

Only owned props enter the declaration buffer. The callback runs on the UI
thread every time its node is declared and can capture non-Send resources.
A callback is shared by all instances of that registration. Use keyed Rust
state for per-instance data. Only emit actions on events.

## Reload while editing

Run the [hybrid example](examples/hybrid.rs), click Add, then edit the
label in [hybrid.tyl](examples/hybrid.tyl). The count survives and the
Rust Reset button remains usable. The optional `watch` feature provides
`LiveScript` for `ScriptView`. A file event wakes the host, which compiles
the new source synchronously in `poll_updates`. Forward that method and
`set_wake_callback` when embedding it. Check `reload_error()` for failures.
A bad edit leaves the previous module, state and controls active.

For manual reload use `ScriptView::reload` and request a host rebuild.
Call-site IDs can change on recompilation. Use a stable nonempty
`.key("terminal")` on a native component to preserve its identity when
editing surrounding code under the same retained parent. A changed parent
may remount the subtree.

## Script-owned state

The [counter script](examples/counter.tyl) supplies a `view` and an `update` function. The Rust host defines the state type with `#[derive(tyle::Tyle)]` and passes its initial value to `ScriptView::compile`. The host validates the function signatures, compiles the script once, and renders its declarations using the normal `TreeView` implementation. Clicking a button calls the script's update function and then rebuilds its declaration. If either step fails, the previous valid state and UI remain live.

The current prelude covers rows, columns, scroll containers, text, buttons, switches, checkboxes, spacers and dividers. Layout builders accept the same fluent style names as their Rust counterparts and use trailing closures for content:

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

Both `ScriptView` and `FrameScript` enable Tyle’s incremental GC with automatic collection. The compiler and VM are dependencies of this experimental crate. Applications that only use Rust widgets do not need to link them. Cargo uses the editable checkout at `repos/tyle`. Anvix records its upstream revision in the root `anvix.lock`. Edit Tyle in that checkout and rerun Cargo directly; no push or snapshot refresh is needed. CI checks out the same pinned revision before running Cargo. The local CLI needs Anvix with the `repo` command.
