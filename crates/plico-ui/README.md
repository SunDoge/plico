# plico-ui

An opt-in desktop design system for Plico Tree. Return
`plico_ui::desktop_theme(dark)` from `TreeView::theme` and keep the host's
system font and display scale. Applications may override the returned theme.

```rust
use plico_tree::prelude::*;
use plico_ui::{choice_row, settings_group};

#[component]
fn appearance(ui: &mut Ui, dark: &mut bool) {
    settings_group().show(ui, |ui| {
        choice_row("Appearance", dark, &[("Light", false), ("Dark", true)]).show(ui);
    });
}
```

- Use `TextRole::Body.text(...)` for prose, `Label` for actions, `Section` for
  group labels and `Callout` for metadata. Roles pair weight and size with
  a line height. Apply semantic color separately.
- Use `toolbar_button` for custom labeled content and `icon_button` for a
  square target. Both accept an accessible name and a `ControlSize`.
- Give `sidebar_item` and `list_item` a `SelectionState::new(selected, focused)`.
  Pass pane focus, including when focus moves to a different pane. Use
  `state.foreground(normal)` for custom children on the accent fill.
- Use `group` on the window surface and `settings_group` inside a panel.
  `choice_row` keys each choice by its value, so translated labels may change.
  Keep values unique and key repeated rows by business identity.

## Sizing and surfaces

`ControlSize` supplies the button and field metrics together. The five heights
are 16, 20, 24, 28 and 36 logical points. Use Regular by default and Large
for form entry. Keep a row's full hit area when using a smaller icon.
`SidebarSize` independently pairs 24/32/40 point rows with 18/18/20 point
headers. List row heights remain content dependent.

Use `toolbar_surface(glass).show(ui, |ui| ...)` around toolbar actions.
`action_style(ui, button, size)` resolves the material, contrast and pressed
appearance. Use `SurfaceRole::Content.show(ui, |ui| ...)` for nested content
that should not inherit the toolbar material. These scopes add no layout nodes.

The [macOS 27 Sketch UI Kit](https://www.sketch.com/s/57153a31-3379-4737-8ac6-dbfd6525f052)
informs the logical sizes and text roles. They are Plico defaults, not native
AppKit controls. Row composition references MyGO revision `492277acc` in `ui/sidebar.go` and
`ui/toolbar.go`. Desktop type and color roles follow Apple's
[Typography](https://developer.apple.com/design/human-interface-guidelines/typography)
and [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars)
guidance. Rendering and input use Plico Tree on all platforms.

## Desktop component contracts

Install the theme once in `TreeView::theme`. Plain Tree builders read it
during declaration. The Gallery shell uses the same two presets.

```rust
fn theme(&self) -> plico::Theme {
    if self.compact {
        plico_ui::compact_theme(self.dark)
    } else {
        plico_ui::desktop_theme(self.dark)
    }
}
```

| Family | Regular desktop | Behavior |
| --- | --- | --- |
| Button, toggle button, split button | 24 pt | Primary, disabled and pressed faces keep the same alignment |
| Text, numeric, date, time and choice fields | 24 pt | A framed editor reserves 1 pt per edge. Multiline inputs can grow |
| Checkbox, switch, radio | 24 pt row | Indicator and label share a target. Wrapped labels can grow |
| Tabs and segmented choices | 24 pt track | Track insets are counted once. Switching keeps the same label weight |
| Slider and range slider | 24 pt, 32 with ticks | Thumb stays inside both endpoints |
| Menu, select and completion rows | 24 pt minimum | Shared hover and keyboard geometry. Glass menus retain 40 pt rows |
| Sidebar, tree and table | 32 pt, compact 24 | Header and page navigation use the same collection pitch. Tables can grow with content |
| Tooltip, popover, dialog | 5, 10, 14 pt radii | Tooltips use secondary type. Alerts retain explicit action order and focus |
| Progress, meter and spinner | 6 and 8 pt tracks, explicit spinner diameter | Determinate and indeterminate indicators retain accessible values |
| Scrollbar | 6 pt thumb, 12 pt track | Hit testing and paint use the same geometry including RTL |
| Glass controls | Material owned by toolbar | High contrast and reduced transparency use solid chrome |

Table entries describe the Plico presets and current behavior, not guaranteed
AppKit dimensions. Material-specific animations, custom canvases, mobile
gestures and hosted controls have their own contracts. Compact controls
preserve minimum targets for menus and switches. Avoid recomputing control
height by adding the label, track and border padding independently.

See [family layout tests](tests/families.rs) and [desktop tests](tests/desktop.rs).
MyGO references include `ui/tabs.go`, `ui/menu.go`, `ui/table.go`,
`ui/tooltip.go` and `ui/scrollbar.go` at revision `492277acc`.

## Choosing a desktop control

| Need | Builder | Contract |
|---|---|---|
| Show the current location | [path_control](https://developer.apple.com/design/human-interface-guidelines/path-controls) | Pass root first. Selecting a component returns its index. Narrow panes use the same menu as `.popup()`. The host decides whether navigation succeeds. |
| Browse parent, child and detail | [column_view](https://developer.apple.com/design/human-interface-guidelines/column-views) | Pass one width per divider. The last column fills the remaining space. Dividers support the pointer and arrow keys. Narrow panes scroll horizontally. |
| Group related settings | [group_box](https://developer.apple.com/design/human-interface-guidelines/boxes) | One accessible legend per group. Keep individual fields labeled. |
| Explain a setting | [help_button](https://developer.apple.com/design/human-interface-guidelines/buttons) | Supply a descriptive name for keyboard and screen reader users. Handle activation in the application. |
| Choose a picture | [image_well](https://developer.apple.com/design/human-interface-guidelines/image-wells) | The host handles the chooser request, validates file URIs or PNG data and decodes asynchronously. The well never opens a path. |
| Report a level | [gauge](https://developer.apple.com/design/human-interface-guidelines/gauges) in the Tree prelude | Set `.segments(n)` for a discrete scale. The accessible numeric value stays in the input units. Use progress for a task approaching completion. |
| Navigate ordered pages | [page_control](https://developer.apple.com/design/human-interface-guidelines/page-controls) | A cross-platform adaptation of the mobile pattern. The binding starts at zero, the accessible page number at one. Zero or one page hides the control. |

Use the matching Gallery previews for compact and regular panes. These are
Plico-rendered controls. Apple's guidelines inform their behavior and role,
while the concrete sizes and thresholds are Plico defaults.

## Nova

Use `plico_ui::nova::theme(dark)` in `TreeView::theme` for a compact neutral
palette. The preset keeps native type shaping and uses 32 logical pixels for
ordinary controls, 14 for body text and 16 for icons. Existing desktop themes
keep their own metrics.

```rust
use plico_tree::prelude::*;
use plico_ui::nova;

#[component]
fn preferences(ui: &mut Ui, name: &mut String, enabled: &mut bool) -> bool {
    nova::card().show(ui, |ui| {
        nova::field(text_input("Name", name)).show(ui);
        nova::switch("Enabled", enabled).show(ui);
        nova::button("Save").primary().show(ui).clicked()
    }).inner
}
```

Use `nova::sidebar_item` with a `SelectionState` for focused and inactive
selections. `nova::dialog` uses Tree's native modal focus handling.
Mount `nova::toast_region(next, close_label, close_icon).show(ui)` once at the
window root after page content. Supply a new `Some(Toast)` only for a new
event. A subsequent message replaces the previous one and replays entry.
Pass `None` on ordinary frames.

The visual reference is [shadcn/ui Nova](https://github.com/shadcn-ui/ui/blob/b37b8de86/apps/v4/registry/styles/style-nova.css).
The toast uses Plico's ToastHost and desktop slide transitions.

### Motion

Install `nova::theme(dark)` on the view. Buttons move down one logical pixel
on press without moving the hit target. Fields fade their border and three-pixel
focus ring over 150 ms. Switches use a 150 ms thumb and color transition.
Anchored panels and standard text tooltips enter from the resolved anchor
side, including after a viewport flip.

Keep a single `nova::dialog(title, open).show(ui, ...)` call site mounted
on both open and closed frames. Tree keeps the outgoing contents inert while
the panel fades and scales between 95% and 100% over 100 ms. Reversing
direction continues from the current frame. Conditionally removing the
whole declaration drops its identity and skips exit. With reduced motion
enabled these controls apply the final state immediately, including focus
feedback.
