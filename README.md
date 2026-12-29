# Plico

**A GUI framework that respects Rust’s borrow checker.**

[![CI](https://github.com/SunDoge/plico/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/SunDoge/plico/actions/workflows/ci.yml)

English · [简体中文](README.zh-CN.md)

Write UI with ordinary Rust functions, `if`, `for`, and borrowed data. Handle a
click where you declare the button. Plico combines an immediate-mode authoring
API with retained nodes, layout, text, and rendering caches underneath.

**Alpha / 0.1.0 in development.** APIs are evolving; crates are not yet published.

https://github.com/user-attachments/assets/74b56949-fdf5-4a19-be5b-f88e9007ff3f

## Why Plico?

- **Work with the borrow checker.** UI declarations and their children closures
  run synchronously. Borrow application data for a declaration, handle events
  inline, and release those borrows when it returns. No mandatory signal wrappers,
  hook ordering, or long-lived event closures capturing your application state.
- **Rust syntax, less visual noise.** Build a container with
  `column().gap(12.).show(ui, |ui| { ... })`. Static controls use call-site
  identity, and dynamic lists use business keys. `plico fmt` keeps builder
  chains and nested layouts readable.
- **Immediate API, retained work.** Business updates rerun declarations and
  reconcile retained nodes. Layout, text, and paint have separate caches.
- **Local state when you need it.** Keep shared data in ordinary structs, or
  use `ui.local` for state that lives as long as a component stays mounted.
- **Repeatable previews.** Ordinary Rust executables, rebuild-and-restart development,
  and JSON scenarios with scripted input and a virtual clock for offscreen PNGs.
  App state needs no serialization unless the app chooses it for previews or storage.
  Async work stays in ordinary host tasks. See [preview development](docs/preview.md).
- **A GPU-first renderer.** wgpu is the desktop renderer, with system text and WGSL effects. Optional
  LVGL and browser/WASM paths explore the same declaration model.
  LVGL has been tested on an ESP32-P4 with ESP-IDF.

## A small example

The same function can borrow state owned by its caller. There is no stored event
callback, and the children closure does not need to be `'static`.

```rust
use plico_tree::prelude::*;

#[rustfmt::skip]
fn counter(ui: &mut Ui<'_>, count: &mut u32) {
    column().gap(12.).padding(24.).show(ui, |ui| {
        text("Counter").font_size(28.).show(ui);
        if button("Increment").primary().show(ui).clicked() {
            *count += 1;
        }
        fmt!("Count: {}", *count).show(ui);
    });
}
```

Run `cargo build --locked` from a fresh checkout. Cargo fetches the pinned Tyle revision from GitHub for integration tests.

Run the complete [counter example](examples/counter.rs) with `cargo run --example counter`.

New desktop applications implement `plico_tree::TreeView` and launch with
`plico_desktop::run_tree`. Components are ordinary Rust functions. See
[authoring](docs/authoring.md) and [call-site identity](docs/identity.md).

Use [plico-ui](crates/plico-ui/README.md) for desktop controls,
[plico-shadcn](crates/plico-shadcn/README.md) for shadcn/ui's Nova preset,
or [plico-material](crates/plico-material/README.md) for Material 3.

## Try it

Try the interactive component gallery in a browser using the [Web Gallery build and preview instructions](docs/web.md#运行-gallery).
Build the [component website](website/README.md) with `anvix build //website:build`.

From this checkout:

```sh
cargo run --example counter
cargo run -p gallery
cargo run -p launcher
cargo run -p backend-settings

# Generate and develop an ordinary Rust application.
cargo plico new /tmp/my-plico-app
cargo plico dev /tmp/my-plico-app
cargo plico dev /tmp/my-plico-app --no-watch

# Develop the gallery or format UI declarations.
cargo plico dev apps/gallery
cargo plico fmt --check
```

The gallery includes layout and controls, motion, 2048, streaming Markdown, and
in-app backdrop blur. The CLI also generates application-owned SVG icon sets
on demand, so builds do not need an icon registry or all icons bundled together.
See [CLI usage](docs/cli.md), [icons](docs/icons.md), and
[platform dependencies](docs/native-dependencies.md).

## Backends and boundaries

| Path | Current scope |
| --- | --- |
| wgpu | Default desktop renderer, native system text, WGSL effects and adaptive damage redraw; still under active development |
| LVGL | Experimental native-widget mapping, SDL2/offscreen validation, ESP32-P4 / ESP-IDF hardware tests |
| Bevy | Experimental primary-window UI plugin, shared wgpu device and 3D scene overlay; [usage](docs/bevy.md) |
| Web / WASM | Browser host and split host/UI loading experiments |

Plico is **not** a fine-grained reactive runtime. A business declaration still
executes view code and reconciles nodes; the entire pipeline is not O(changes).
Caching and host-side animation reduce repeated work without changing that model.
Native hot reload has been removed in favor of static rebuilds and scenario previews.
Backends do not yet have feature parity; `no_std` is not integrated.

Desktop windows and captures use wgpu. Historical renderer experiments remain in
the documentation, but no Skia package or Cargo feature is part of the workspace.
Run the default gallery with `cargo run -p gallery`.

## Project map

Framework libraries live in `crates/` with the `plico-` prefix; applications live
in `apps/` without it.

| Area | Packages / directories |
| --- | --- |
| Retained UI and widgets | `plico-tree`: `TreeView`, owned builders, reconciliation and widget-local state |
| Shared types | `plico` |
| Runtime and desktop host | `plico-tree`, `plico-desktop` |
| Typed host services and tasks | [`plico-app-host`](docs/host-services.md) |
| Rendering and platform integration | `plico-renderer`, `plico-shell`, `plico-native`, `plico-text` |
| Alternative backends |  `plico-lvgl`, `plico-web-host` |
| Development tools | `plico-cli`, `plico-macros` |
| Rich content | `plico-markdown`, `plico-editor`, `plico-terminal` |
| Applications | `apps/gallery`, `backend-settings`, `launcher`, `terminal`, `services-demo`, `web-demo`, `lvgl-esp32p4` |

Plico maintains the reused Wabou code here; normal builds do not require a Wabou checkout.

[Documentation](docs/README.md) · [Implementation status](docs/status.md) ·
[Architecture](docs/architecture.md) · [Contributing](docs/contributing.md)
