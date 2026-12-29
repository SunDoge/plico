# System-wide hotkeys

Plico follows MyGo's host-owned global shortcut model: register once outside
`show`, keep resources in the executable across UI reloads, and deliver activations
on the event-loop thread. The Rust implementation uses
[Tauri's global-hotkey](https://github.com/tauri-apps/global-hotkey) 0.9.0 for
accelerator parsing and native Windows and macOS registration. Plico uses
`x11rb` for X11 grabs and [ashpd](https://docs.rs/ashpd/0.13.13/ashpd/) for the
Wayland XDG GlobalShortcuts portal. MyGo's `modules.go` and Linux
`hotkey_portal.go` were read as design references; no Go implementation was copied.

Nothing is enabled by default. Renderer-free services are exposed by
`plico-native` with `global-hotkeys`; native shell integration is exposed by
`plico-shell` with the same feature. The normal Plico core, wasm and ESP-IDF
builds do not acquire this dependency graph.

## Shell integration

```toml
plico-shell = { path = "../plico/crates/plico-shell", features = ["global-hotkeys"] }
```

Use `GlobalHotkeyExtension` with `run_windows` via `EventLoopOptions::extensions`:

```rust
use plico_shell::{ExtensionContext, WindowResourceKey};
use plico_shell::hotkeys::{GlobalHotkeyBinding, GlobalHotkeyExtension, HotkeyEvent};
let extension = GlobalHotkeyExtension::new(
    vec![GlobalHotkeyBinding {
        id: "show-launcher".into(),
        accelerator: "CmdOrCtrl+Shift+K".into(),
        description: "Show the launcher".into(),
        action: window_key,
    }],
    |event: &HotkeyEvent, window: &WindowResourceKey, cx: &mut ExtensionContext<'_>| {
        match event {
            HotkeyEvent::Pressed { activation_token, .. } => {
                cx.show_window_with_token(*window, activation_token.as_deref());
            }
            HotkeyEvent::Failed { message, .. } => eprintln!("Hotkey: {message}"),
            _ => {} // Registration/release is not an activation.
        }
    },
);
```

The extension creates registrations only after the OS event loop starts. Native
callbacks enqueue value events and wake an idle loop; the user handler runs on
that loop and can show/hide windows or send a host-service message. Actions need
not be `Clone` or `Send`, and no UI closures or application state cross the module
ABI. Shutdown/drop unregisters keys. This small host callback is not a widget
callback retained by the UI engine.

The example toggles a window with Ctrl/Cmd+Shift+K and logs its state with
Ctrl/Cmd+Shift+L. On Wayland, install a `plico-hotkeys.desktop` entry in
`$XDG_DATA_HOME/applications` (normally `~/.local/share/applications`) with
`Name=Plico Hotkeys` and `Exec` pointing at the built example. The isolated
KWin test below creates this entry in a temporary home.

```sh
cargo run -p plico-shell --features global-hotkeys --example global_hotkeys
```

## Direct service API

For another window host, construct `plico_native::hotkeys::GlobalShortcuts<A>`
on its native event-loop thread, passing a wake callback. Use
`register(id, accelerator, description, action)`, `is_registered(id)`, `status(id)`,
`action(id)`, `try_next()`, `unregister(id)` and `unregister_all()`.

Use one manager for the application's shortcuts. Register actions together
during initialization. If the executable is called `editor` and the desktop
entry is `org.example.Editor.desktop`, use
`GlobalShortcuts::new_with_app_id(wake, "org.example.Editor")`.

IDs identify application actions and should remain stable across runs. Equivalent
accelerators and duplicate IDs in a manager are rejected without replacing the
existing action. OS registration errors retain their details. An already queued
event from an unregistered or rebound ID cannot invoke its replacement action.
The native router filters repeat presses while a key is held. On macOS and
Windows it owns `global-hotkey`'s process-wide event handler. Use that handler
through Plico when the hotkey service is active.

## Wayland semantics

On a Wayland desktop, Plico selects the portal rather than attempting XWayland
key grabs. A successful `register` means **queued**, with `Pending` status;
`try_next()` later reports `Registered` or `Failed`. The desktop may display a
confirmation UI, choose another accelerator, or refuse the request. Use the
returned trigger label instead of claiming the requested chord is active.
`is_registered` includes pending requests; inspect `status` for readiness.
After failure, unregister the ID before retrying. Desktop shortcut-label changes
and session loss also generate events.

The host registers its desktop ID via the [portal Registry](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html)
on a dedicated D-Bus connection before creating the shortcuts proxy. The shell
uses the primary window's `WindowOptions::app_id`. Without an explicit ID the
manager uses the GIO desktop entry for this process or the executable name.
Flatpak and Snap use the sandbox identity. If the host registry rejects the ID,
the manager reports a failure and stops before creating an anonymous session.
Check that the desktop entry is installed and the portal supports Registry.

One worker owns one live [GlobalShortcuts session](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
per manager. It collects registrations during session setup, reuses saved
shortcuts when their IDs and descriptions match, and otherwise binds the set
in one request. The portal allows one bind per session. Adding or removing
actions later closes the previous session before opening one for the remaining
actions. Removing the last action or dropping the manager closes the session.
Setup and close have time limits. Desktop authorization runs off the UI thread.

On Plasma 6.3, restoring a session can replace the display name with the raw
ID. Plico preserves the previous name for an existing, approved action and
checks for conflicts where KDE reports a preferred shortcut without assigning
it. Plico leaves existing shortcut groups and custom key assignments intact.
When upgrading from anonymous groups, quit the old app and remove only its
obsolete `token_ashpd_*` groups in **System Settings → Keyboard → Shortcuts**
before the first launch. If the new group already exists with empty bindings,
assign the desired keys there.

The desktop host supplies an exported parent to the authorization dialog,
preferring a focused window and otherwise the first available toplevel.
Registration can proceed without a parent if the compositor cannot provide
its handle.

Unsupported desktops return an asynchronous error. Pass the portal's optional
`activation_token` to `show_window_with_token`. The native Wayland driver
uses it once for the target surface, deferring activation until presentation
when the window needs to be mapped. The compositor decides whether to grant focus.
The isolated window test verifies token forwarding. The nested KWin test
exercises portal registration and checks that each restored window receives
keyboard focus. Approval and focus behavior still depend on the target desktop.

## Validation and X11 provenance

Headless unit tests cover alias conflicts, grouped registrations, partial
approvals, trigger changes, stale deliveries and per-action press tracking. Local Linux/Xvfb tests
exercise real unfocused key delivery, conflicts, unregister, Drop and missing
DISPLAY handling:

```sh
cargo test -p plico-native --features global-hotkeys --lib
xvfb-run -a env -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 \
  cargo test -p plico-native --features global-hotkeys --test global_hotkeys \
  -- --ignored --test-threads=1
# Requires fakeland, KWin, the KDE portal and dbus-monitor.
bash scripts/wayland-hotkeys-smoke.sh
```

These OS tests are opt-in locally; normal CI does not run desktop automation.
Linux Clippy and Windows compilation include the optional API. Linux/X11 has
been exercised locally. The KWin test launches the same application twice,
checks both shortcuts in one named group, and verifies that the second launch
restores its bindings without another bind request. Windows and macOS pass
cross-compilation. Native runtime behavior still needs those environments.

The [X11 adapter](../crates/plico-native/src/hotkeys/native/x11.rs) derives from
`global-hotkey` 0.9.0, revision `b4185ab2f37b62e4d1bd2b8410fcf93e338f55fc`.
It waits for X11 setup, propagates worker failures, and checks each XUngrabKey
before reporting successful release. It retains the upstream 50 ms polling
interval for X11 events and wakes the worker immediately for commands.
[Original licenses](../licenses/global-hotkey/) are included.
