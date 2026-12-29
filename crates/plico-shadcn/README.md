# plico-shadcn

Native Plico Tree components styled after shadcn/ui. Nova is the default
preset. Import the crate directly with `use plico_shadcn as shadcn;`.
Controls share the desktop selection and toolbar primitives from `plico-ui`.
Tree handles input, focus, accessibility and animation timing.

## Nova

Use `plico_shadcn::theme(dark)` in `TreeView::theme` for a compact neutral
palette. The preset keeps native type shaping and uses 32 logical pixels for
ordinary controls, 14 for body text and 16 for icons. Existing desktop themes
keep their own metrics. To use Nova sizing with your own colors, set
`theme.metrics = plico_shadcn::metrics();` on your existing theme.

```rust
use plico_tree::prelude::*;
use plico_shadcn as shadcn;

#[component]
fn preferences(ui: &mut Ui, name: &mut String, enabled: &mut bool) -> bool {
    shadcn::card().show(ui, |ui| {
        shadcn::field(text_input("Name", name)).show(ui);
        shadcn::switch("Enabled", enabled).show(ui);
        shadcn::button("Save").primary().show(ui).clicked()
    }).inner
}
```

Use `shadcn::sidebar_item` with a `shadcn::SelectionState` for focused and inactive
selections. `shadcn::dialog` uses Tree's native modal focus handling.
Mount `shadcn::toast_region(next, close_label, close_icon).show(ui)` once at the
window root after page content. Supply a new `Some(Toast)` only for a new
event. A subsequent message replaces the previous one and replays entry.
Pass `None` on ordinary frames.

The visual reference is [shadcn/ui Nova](https://github.com/shadcn-ui/ui/blob/b37b8de86/apps/v4/registry/styles/style-nova.css).
The [upstream MIT notice](LICENSE-shadcn.md) accompanies this port.
The toast uses Plico's ToastHost and desktop slide transitions.

## Motion

Install `shadcn::theme(dark)` on the view. Buttons move down one logical pixel
on press without moving the hit target. Fields fade their border and three-pixel
focus ring over 150 ms. Switches use a 150 ms thumb and color transition.
Anchored panels and standard text tooltips enter from the resolved anchor
side, including after a viewport flip.

Keep a single `shadcn::dialog(title, open).show(ui, ...)` call site mounted
on both open and closed frames. Tree keeps the outgoing contents inert while
the panel fades and scales between 95% and 100% over 100 ms. Reversing
direction continues from the current frame. Conditionally removing the
whole declaration drops its identity and skips exit. With reduced motion
enabled these controls apply the final state immediately, including focus
feedback.
