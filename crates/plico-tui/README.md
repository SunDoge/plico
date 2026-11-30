# Plico TUI experiment

Declare the outer layout with Plico and put unmodified Ratatui widgets into it.
The adapter lays out each declaration in terminal cells using Taffy and sends
the resulting rectangle to the widget. Ratatui owns the terminal buffer and
the diff between draws.

```sh
cargo run --locked -p plico-tui --example queue
```

Use Tab to switch between the job table and the progress view. Up and Down
select a job. Esc or q exits. The sample uses Ratatui's original Table, Tabs,
Gauge and TableState.

```rust
row(cx).gap(1) + |cx| {
    text(cx, "Jobs").weight(700);
    widgets.widget(column(cx).grow(1.).height(1), Tabs::new(["All", "Running"]));
};
```

Use `widgets.stateful(region, widget, &mut state)` when the widget has
Ratatui state. The widget and state may borrow from the app until the frame
finishes. A view function that takes both an app reference and
`Widgets<'frame>` ties them together with a named lifetime, as the queue
example shows.

The experiment supports Plico layout containers and plain text. The sample
handles key and resize events with Crossterm. Plico control event routing,
scrolling, and pixel effects are outside the experiment. The adapter builds
a Taffy tree on each draw and retains the Plico declarations across draws.

```sh
cargo test --locked --profile ci -p plico-tui --all-targets
```

Ratatui's TestBackend checks CJK cell widths and columns, native widget
selection, and how a borrowed widget's rectangle responds to a resize.
