# Synchronous local state and host tasks

UI declarations remain synchronous.

## Component-local state

```rust
use plico_tree::prelude::*;

#[component]
fn counter(ui: &mut Ui<'_>) {
    ui.local(|| 0_u32, |count, ui| {
        text_fmt(format_args!("Count: {count}")).show(ui);
        if button("Increment").show(ui).clicked() {
            *count += 1;
            ui.request_rebuild();
        }
    });
}
```

`ui.local` passes the retained value by mutable reference. The macro assigns a
compile-time key in the current component scope so a conditional sibling can
appear without changing the counter's identity. Repeated instances in a dynamic
list need a business key. An unannotated scope uses declaration order for its
implicit children.

The current parent retains the state without adding a layout node. Each widget
declared by the callback participates directly in the parent's layout. Wrap
widgets in a row, column or box when they should occupy one layout item.

Initialization runs once per mount. The tree releases the state on unmount.
Keep shared or durable state in application structs, persistent storage or a
host service.

## Host-owned tasks

A `HostService` owns each `plico_app_host::tasks::Task<T, E>`. Only the task's
status enters the UI snapshot. Enable the optional `archive` feature on
`plico-app-host` if your transport needs rkyv support for `TaskStatus`.

```rust,ignore
// In the host service, when handling a save command:
let future = self.save.start(async move { api.save(document).await });
self.executor.spawn(future);

// HostService::poll, after its wake callback posts a host event:
let changed = self.save.poll();
// Project self.save.status() into your existing value-only service snapshot.
```

Supply the service's wake callback to `Task::new`, or use `Task::default()` and
forward `HostService::set_wake_callback` to `Task::set_wake_callback`. Updating
the callback also updates already pending tasks. `start` returns an owned Future
that does not borrow Task; it can run on another thread when its inputs/results
are Send. The facility does not install an executor, create a thread or poll IO
on the UI thread. The app still consumes a typed service snapshot and emits
commands, using the existing service bridge.

States are Idle, Pending, Ready(Result<T, E>) and Cancelled. Completion wakes the
host once, and `poll` drains it. Replacing, cancelling, resetting or dropping a
task invalidates older completions, including their late wake notifications.
Dropping the returned Future reports cancellation when still current. Cancellation
invalidates results; retain and abort your executor's handle if you also want to
stop polling the underlying operation. A server-side effect cannot be rolled back
by cancelling its receiver. Poll completion before exposing a fresh snapshot.

Keeping Task in the host permits it to survive UI-module replacement without moving
Futures across the split-host value boundary. `TaskStatus<T, E>` and `TaskCommand<I>` are serializable. A single-task app can
use these directly as its `TreeServiceApp::Snapshot` and `TreeServiceApp::Command`:

```rust,ignore
let mut save = services.task();
if button("Save").disabled(save.pending()).show(ui).clicked() {
    save.start(document.clone());
}
match save.status() {
    TaskStatus::Idle => {}
    TaskStatus::Pending => {
        text("Saving...").show(ui);
        if button("Cancel").show(ui).clicked() { save.cancel(); }
    }
    TaskStatus::Ready(Ok(result)) => { text(result.as_str()).show(ui); }
    TaskStatus::Ready(Err(error)) => { text(error.as_str()).show(ui); }
    TaskStatus::Cancelled => { text("Cancelled").show(ui); }
}
```

`TaskService::new(operation, spawn)` implements HostService for this protocol.
It runs the async operation on the supplied executor, maintains snapshot revisions,
and forwards wake notifications. The operation factory should only construct a
Future; put IO and expensive work inside it. Result and error snapshots must support Clone. Serde is required only when
passing these values across the split-host protocol.
TaskUi borrows the existing snapshot/outbox, with no per-declaration task creation.
Commands take effect when the host receives the outbox; status during the current
declaration is still the input snapshot. Larger apps can compose TaskService
instances and project their statuses into their own Snapshot/Command enums.

Run `cargo run -p plico-app-host --example task_service` for a headless UI/host round
trip with success, failure, cancellation and pending-task survival across UI
session recreation. It uses a deterministic mock executor owned by the service host.

Validation: core local-state tests cover keyed instances, conditional calls,
unmount/reset, equal writes and non-Clone value destruction. Task tests cover
completion, replacement, dropped futures, cancellation, late results, host drop
and background-thread completion. Run `cargo run -p plico-tree --example local_state`
for a Tree component with private state.

## Persistent local storage

```rust
let draft = ui.persisted_state("draft", String::new);
let expanded = ui.persisted_state("advanced", || false);
```

`Ui::persisted_state` returns a typed `plico_tree::LocalState<T>` with read, set and update
methods. Values survive route or component unmount. The declared ancestor keys
and the component scope isolate slots with the same name. Use business keys in
dynamic lists and keep the entire key path stable when the app needs to restore
values across versions. A path derived from call sites can change as code moves.

The host reads and writes the versioned MessagePack bytes. Desktop apps can use
`EventLoopOptions::persist_app` to save and restore the initial window's
`TreeSource` values. Hosts managing their own storage can use `Tree` directly.

```rust,ignore
tree.load_persisted(&saved_bytes)?;
let bytes = tree.dump_persisted()?;
```

An invalid snapshot leaves live values intact. A saved value that fails typed
decoding falls back to its initializer, and `Tree::take_persisted_resets`
returns the diagnostic. Unopened slots are preserved on export. An encoder
error aborts the complete export.

Use `Ui::remove_persisted_state` to forget one named value,
`Ui::clear_persisted_scope` for the current component's values, or
`Tree::clear_persisted` for the whole store. Perform removal in response to
an action or from the host. A previously acquired handle still holds its
original value, so reacquire handles after a restore or reset.

Run `cargo test -p plico-desktop --test persisted_state` to exercise the
desktop host's `FrameSource` checkpoint hooks.
