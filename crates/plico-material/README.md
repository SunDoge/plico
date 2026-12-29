# plico-material

Opt-in Material 3 components for Plico Tree. This crate depends on Plico and
`material-colors`. Windowing and GPU rendering are only needed for the example.

```sh
cargo run --locked -p plico-material --example material_gallery
mise run test:rust -- -p plico-material
```

The example lets you change the seed and appearance. Set
`PLICO_MATERIAL_CAPTURE=reports/material` when running the example to write
light, dark and compact PNGs instead of opening a window.

## Using a theme

Keep the generated theme in application state. Regenerate it when the seed,
scheme variant or contrast changes. Seeds are RGB values (0xRRGGBB).
The TreeView theme supplies the platform and normal Plico controls. Providing
the palette also gives Material controls their additional surface roles.
With no provider, controls use the default violet palette in the host's mode.

```rust
use plico_material::{self as m3, MaterialTheme};
use plico_tree::prelude::*;

#[derive(Default)]
struct Preferences {
    colors: MaterialTheme,
    dark: bool,
    alerts: bool,
}

impl TreeView for Preferences {
    fn theme(&self) -> Theme {
        self.colors.palette(self.dark).theme
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.colors.palette(self.dark).provide(ui, |ui| {
            m3::Card::Outlined.show(ui, |ui| {
                m3::switch("Dark mode", &mut self.dark).show(ui);
                m3::checkbox("Notifications", &mut self.alerts).show(ui);
                if m3::button("Reset").show(ui).clicked() {
                    self.alerts = false;
                    ui.request_rebuild();
                }
            });
        });
    }
}
```

## Reusing the feedback in other themes

Import `StateLayer` and `SwitchMotion` from `plico_tree::widgets`. Neither
requires Material. Use `StateLayer::new(0.08, 0.10).apply(button, &theme, fill, ink)`
to derive hover and pressed colors. For a local halo, enable `.track_hover()`
and `.track_press()` and sample `layer.opacity(ui, disabled, animation)` inside
`.show_children`. In a switch, sample `SwitchMotion::sample(ui, on, disabled, animation)`
once there and use `center_x(width, height)` and `diameter(off, on, pressed)`
to draw the thumb. The enclosing button retains its hit area.

## Scope

The crate includes the 15 type roles, five button styles and sizes, icon buttons,
regular and extended FABs, cards, switches, checkboxes, filter chips, radio
groups, top app bars, tabs, bottom navigation and modal drawers. Use
`text_field` for labeled entry and `search_bar` for filtering. The anchored
menu, confirmation dialog, date picker, draggable bottom sheet and snackbar
reuse Tree input and focus handling. Linear and circular progress accept
`Some(fraction)` or `None` for indeterminate work.

Mount overlays on every frame, including when closed, so the host can finish
dismissal. Drawer and sheet content can call `close_panel(ui)`. Date changes
are committed only on OK. Call `Snackbar::post` from an action, then
`show(ui, bottom_inset, optional_action)` after the page content. The host
clock drives its five-second timeout. See `apps/material-weather` for a
working Android example and `docs/android.md` for packaging.

This is a subset of Material 3. The app bar uses the small layout, tabs use
a shared sliding indicator, the text field has a persistent label and the
date picker selects a single date. Text uses platform fonts. Icons accept
Plico SVG assets. Material Symbols, switch dragging and the full Expressive
shape system are outside this implementation.

Color generation, type and size values and control treatments follow
[H2Sxxa/nsh-m3](https://github.com/H2Sxxa/nsh-m3/tree/d202c19c6f13041f32a92c01b2acca3305c5c283)
(MIT, see LICENSE-nsh-m3). No NSH checkout or JavaScript runtime is required.

## Tyle composition experiment

Run `cargo run --locked --profile ci -p plico-material --example tyle` from the
workspace root. The sample uses local state to simulate a sync operation.
`tyle/material.tyl` defines the small app bar, filled, elevated and outlined
cards, three text styles and determinate progress controls. The sample in
`examples/tyle/sync.tyl` composes them and handles Sync now and Reset.
The host supplies palette roles and registers two native progress primitives
for drawing and accessibility. The buttons use the standard Plico builder.
Tyle is a development dependency only.

Run `mise run test:rust -- -p plico-material --test tyle -- --include-ignored`
with a wgpu adapter to compare both themes against the Rust implementation.
The capture test writes the paired PNGs under `reports/m3/` and checks
every pixel of the initial frame. The regular tests check semantic bounds
and the sync interaction without requiring a GPU.
