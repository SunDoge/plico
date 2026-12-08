# Plico TUI experiment

Declare the outer layout with Plico and put unmodified Ratatui widgets into it.
The adapter resolves `plico-tree` layout in terminal cells and passes the visible
rectangle to each widget. Ratatui owns the terminal buffer and the diff between
draws.

```sh
cargo run --locked -p plico-tui --example queue
```

Use Tab and Shift+Tab to move between the tab bar and job table. With the tab
bar focused, Left and Right switch between Jobs and Progress. With the table
focused, Up and Down select a job. Esc or q exits. The sample uses Ratatui's
original Table, Tabs, Gauge and TableState.

```rust
use plico_tree::widgets::{column, row};
use plico_tui::text;

row().gap(1.).show(ui, |ui| {
    text("Jobs").weight(700).show(ui);
    let slot = widgets.focusable(ui, column().grow(1.).height(1.));
    for key in slot.keys() {
        // Update the selection here.
    }
    slot.render(Tabs::new(["All", "Running"]).select(selected));
});
```

Use `slot.render_stateful(widget, &mut state)` for Ratatui widgets that take
state. Use `widgets.widget` and `widgets.stateful` for display-only regions.
The widget and state may borrow from the app until the frame finishes. A
view function that takes both an app reference and
`Widgets<'frame>` ties them together with a named lifetime, as the queue
example shows.

The terminal driver passes logical keys to `TerminalUi::dispatch_key` and
draws after each handled event. The default `crossterm` feature provides the
key conversion. Plico tracks focus in visible declaration order and routes
keys to the focused region. Each component decides how those keys change its
Ratatui state.

Use `plico_tui::text` for labels measured in terminal cells. The terminal
host supports Plico layout containers, plain text and keyboard focus, and
reuses the retained layout between draws. Mouse routing, scrolling and pixel
effects remain outside the experiment.

```sh
cargo test --locked --profile ci -p plico-tui --all-targets
```

Ratatui's TestBackend checks CJK cell widths, native widget selection, resize,
forward and backward focus traversal, and key delivery to the focused widget.
