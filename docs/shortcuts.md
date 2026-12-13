# Window-local keyboard shortcuts

`TreeView::on_unhandled_key(&KeyEvent, Duration)` and
`TreeServiceApp::on_key_event(&KeyEvent, &mut Services<_, _>)` receive full fallback events, including modifiers, the logical
key without modifiers, physical code, location and repeat/synthetic flags. The
same event type is exported by `plico` and `plico-renderer`.
It has no renderer/window dependency in the application protocol.
Synthetic hosts use `KeyEvent::logical(phase, key, modifiers)` for transitions
without committed text or a physical code; desktop and browser recipes share
these defaults.

```rust
use plico::{KeyEvent, Shortcut};

// Inside an implementation of TreeView.
fn on_unhandled_key(&mut self, event: &KeyEvent, _now: std::time::Duration) -> bool {
    if Shortcut::primary("k").matches(event) {
        self.command_palette_open = true;
        true
    } else if event.modifiers.is_empty() && event.key == "F5" {
        self.reload_requested = true;
        true
    } else {
        false
    }
}
```

`primary` means Command on macOS and Control elsewhere. `new` accepts explicit
`Modifiers`, `.shift()` requires Shift, and `physical("KeyK", modifiers)` binds
physical position rather than the keyboard layout's logical key. Matching is
exact: additional Alt/Shift/Meta/Control modifiers do not accidentally trigger
a binding. Automatic repeats are ignored unless `.repeating()` is requested.
Key-up and synthetic focus-recovery events never trigger `Shortcut`.

Native, WASM and scripted fallback input uses the same `KeyEvent` route.

## Shortcuts scoped to a container

Declare shortcuts once inside the container's children. The nearest matching
ancestor of the focused control receives the activation after the control has
had a chance to handle input.

```rust
use plico::Shortcut;

const SEARCH: &[Shortcut] = &[Shortcut::primary("k")];
if ui.scoped_shortcuts(SEARCH).is_some() {
    open_editor_search();
}
```

Window-wide shortcuts can still use `on_unhandled_key`.

## Routing and static hosts

Focused controls, text editing and IME retain priority. Copy/Paste in a text
field stay with that field; an unhandled Ctrl/Cmd+K can reach the app even while
the field is focused. Plain text is not intercepted. During IME composition or
while a popup/modal owns input, the application fallback is suppressed.
These are fallback shortcuts, not a capture-phase override of editor behavior.

Desktop views receive full events through `TreeView::on_unhandled_key`.
`TreeServiceView` forwards that hook to the application and its service context.
Typed service commands from a consumed shortcut follow the same outbox path as
button clicks. Scenario recipes can send the same structured key events without
adding a separate dynamic-module protocol.

The Rust testing protocol supports `Command::KeyEvent { event }` alongside the
existing simple `Command::Key`. Tests can send real combinations without OS
coordinates or a window.

Use the optional [global hotkey service](global-hotkeys.md) for system-wide bindings.

`Router::handle_key_event` implements the usual history bindings after controls
decline them: mouse Back/Forward, Command+[ / Command+] on macOS, and Alt+Left /
Alt+Right elsewhere. Native and browser hosts expose the same DOM-compatible
physical key codes (`KeyK`, `BracketLeft`, …), so `Shortcut::physical` does not
depend on a backend's debug formatting.
