# Radix-style components for Plico

The [settings example](examples/settings/main.tyl) is a Tyle view and reducer with synthetic state. It does not persist preferences. Run it from the Plico workspace. Cargo fetches the pinned Tyle revision from GitHub.

```sh
cargo run --locked -p plico-tyle --example radix --features desktop,packages,watch
mise run test:rust -- -p plico-tyle --features watch,packages,bytecode
```

With `watch`, edit a page in `tyle/examples/settings` or a component under
`tyle/radix` and save. For example, toggle Automatic backups and change
the heading in `main.tyl`. The window keeps the current settings. A failed
edit prints a diagnostic and leaves the previous UI interactive. The terminal
reports the reload duration, including compilation and validation. It excludes
layout, GPU work and display latency. Omit `watch` for a one-time load.

## Consume the package from Git

Create a Tyle project beside the app's build script. Pin the same **full Plico commit** for Cargo and Tyle. Replace the placeholder after the commit is published.

```toml
# tyle.toml
[package]
name = "github.com/example/app"

[dependencies]
radix = { git = "https://github.com/SunDoge/plico.git", rev = "<40-hex-Plico-commit>", package = "tyle/radix" }
```

Run `tyle fetch` in that directory, commit `tyle.toml` and `tyle.lock`, and let Tyle manage its shared module cache (override with an absolute `TYLE_MODULE_CACHE` path). Run the same fetch in a new CI checkout. Use a tag instead of a revision only when a published tag includes the package. For an unpublished local commit, a direct dependency can use an absolute `file:///...` Git URL. A working tree change alone is invisible to Git consumers.

```tyle
import "radix" as rx;
import "radix/forms";

pub fn view(state: Model) -> void {
    rx::card().show() {
        rx::title("Notifications").show();
        forms::switch_field("Activity", "Include device changes", state.enabled, "toggle");
    }
}
pub fn update(state: Model, action: str) -> Model {
    if action == "toggle" { return .{ enabled: !state.enabled }; }
    return state;
}
```

### Compile and link only the required native controls

Enable `packages,bytecode` on the **build dependency** and only `bytecode` on
the runtime dependency with default features off. Pin Tyle to the same revision
as [the host](../crates/plico-tyle/Cargo.toml). Share the Rust snapshot type
between the build script and application, for example
`#[derive(Clone, Default, tyle::Tyle)] struct Model { enabled: bool }`.

In `build.rs`, compile the package relative to the directory containing
`tyle.toml`. Pass every Rust entry point. This example includes the state
reducer. For a host-controlled panel pass only `&["view"]`.

```rust
let root = std::path::Path::new(".");
let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
for path in ["tyle.toml", "tyle.lock", "src/ui/settings"] {
    println!("cargo:rerun-if-changed={path}");
}
let built = plico_tyle::build_package::<Model>(root, "src/ui/settings", &["view", "update"])?;
built.write(&out, "settings")?;
```

In the application, load the bytecode and its generated registration table together.

```rust
let (module, controls) = plico_tyle::include_package!("settings").load()?;
let view = plico_tyle::ScriptView::from_module(module, Model::default(), controls)?;
```

For a host-controlled panel use `plico_tyle::include_package!("settings").panel(snapshot)?`.
The build host supplies the full built-in SDK. Tyle prunes the verified IR and
inspects reachable imports, including conditional calls. The generated table
references only selected factories. Unknown host imports fail the build.
Basic widgets use the shared declaration protocol and need no extra factory.
Custom host registrations can still use `NativeComponents::compile_package`
directly. A standalone CLI without the host prelude cannot resolve UI imports.


For release builds, serialize the module with `to_bytecode()` in the build script. Include the image in the app and load it with `plico_tyle::load_bytecode`. Use `ScriptView::from_module` for a Tyle reducer or `ScriptPanel::from_module` for a Rust-controlled snapshot. Register the same primitives at build and load time. Disable default features and enable only `bytecode` for the runtime dependency. The Cargo workspace uses the Anvix checkout via a root patch. Downstream Rust applications use the pinned Git dependencies.

## Imports and capabilities

| Import | Components | Host registration |
| --- | --- | --- |
| `radix/tokens` | Four control sizes, insets, radii and type scale | Pure Tyle, usable independently |
| `radix` | Typography, button variants, icon button, toggle, link, toolbar, tooltip, sidebar, navigation item, card, inset, stack, avatar initials, badge, callout, separator, scroll area, disclosure | Base UI |
| `radix/content` | Data list with labelled items, code, keyboard key, blockquote, static skeleton, collapsible, toggle card, shortcut button | Base UI |
| `radix/forms` | Field group, label, checkbox, switch, switch field | Base UI |
| `radix/input` | Plain text field and area | `with_text_input` |
| `radix/choice` | Select and radio group | `with_select`, `with_radio_group` |
| `radix/navigation` | Tabs, segmented control, accordion | `with_tabs`, `with_segmented` |
| `radix/range` | Slider | `with_slider` |
| `radix/menu` | Dropdown menu | `with_menu` |
| `radix/overlays` | Dialog and alert dialog | `with_modal` |
| `radix/popover` | Anchored popover | `with_popover` |
| `radix/indicators`, `radix/spinner` | Progress bar and spinner | `with_progress_bar`, `with_progress_ring` respectively |

For manual compilation, register the listed primitives for each import. Generated packages handle this automatically. A label and stable action are paired by `rx::item(caption, action)`. For text and sliders, the payload follows the caller's action prefix. Reserve distinct prefixes. **Never pass passwords, authentication tokens or decrypted vault values into the script.** Keep sensitive controls in Rust and mount the script beside them.

Sizes and variants belong to Tyle. Rust supplies retained state, input semantics, focus traversal, text editing and overlay placement. Packages return builders so the application can attach trailing bodies at the call site. Ordinary nodes use automatic call-site identity. In loops use `keyed(id) { ... }` with a stable business ID. This library implements native Plico controls inspired by Radix Themes and Primitives. It does not embed a browser or provide React API compatibility.


## Composing content

See the [Security tab](examples/settings/security.tyl) for a complete example.
The parent owns the expanded and pressed states. A collapsed body is not mounted.
The keyboard key and shortcut button display a hint. The host still owns shortcut
registration. The example uses the focused button's built-in Enter action.

```tyle
import "radix/content" as content;

pub fn view(state: Model) -> void {
    content::collapsible("Details", state.open, "toggle").show() {
        content::data_list().show() {
            content::data_item("Revision").show() { content::code(state.revision); }
            content::data_item("Save").show() { content::kbd("Ctrl"); content::kbd("S"); }
        }
    }
}
```
