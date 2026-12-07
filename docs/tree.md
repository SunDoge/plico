# Plico Tree (`plico-tree`) — Owned Builders & Open Retained Widget Tree

`plico-tree` is Plico's v2 UI core: an **immediate-mode declaration API with owned value builders**, **`#[track_caller]` identity with optional component namespaces**, and an **open, hierarchical retained `Widget` tree** rendered directly through `plico-wgpu`.

## Design Pillars

1. **Owned Value Builders (Zero Borrow Lifetimes, Zero `Drop` Submission)**
   - Widgets are plain owned values (`column()`, `row()`, `grid()`, `text()`, `button()`, `switch()`, `checkbox()`, `text_input()`, `slider()`, `scroll()`, `modal()`, `form()`, `field()`, `aspect_fit()`, `bitmap()`, `svg()`, `icon()`, `hosted()`, plus composed `badge`, `progress`, `segmented`, `collapsible`).
   - Builders submit explicitly via `.show(ui)` or `.show(ui, |ui| { ... })`. Builders can be configured before they borrow the UI cursor.
2. **Minimal `Ui` Surface**
   - `Ui` intentionally exposes **no widget methods** (`ui.text`, `ui.button`, etc.).
   - `Ui` only provides tree & runtime primitives: `scope`, `keyed`, `memo`, `provide`, `env::<T>()`, `local`, `time`, `theme`, `widget`, `container`.
   - Native window metrics supply `ui.display_preferences()` and `ui.safe_area()`. The tree resolves high-contrast colors from the app theme, applies the glass fallback for reduced transparency, and pauses built-in decorative animation for reduced motion.
   - `ui.widget` and `ui.container` return a mount-scoped `NodeId`. Use business keys to reconcile declarations and `ui.rect_of(id)` to read the last layout of another mounted node. Geometry is unavailable before layout and after unmount. A remount gets a new ID, including for accessibility and IME.
3. **Full Readable Style Names + Common Helpers**
   - Full property names (`.padding()`, `.background()`, `.radius()`, `.font_size()`, `.border()`) paired with ergonomic helpers (`.width_full()`, `.height_full()`, `.size_full()`, `.center()`).
   - [Formatting owned builders](#formatting-owned-builders) documents the `plico fmt` layout for declarations.
4. **Open Hierarchical Retained `Widget` Tree**
   - Built-in widgets (`Flex`, `Grid`, `Text`, `Button`, `Toggle`, `TextInput`, `Slider`, `Scroll`, `Form`, `AspectFit`, `Modal`, `Bitmap`, `Svg`, `Hosted`) and user/framework widgets all implement the same `Widget` + `WidgetSpec` traits (`layout`, `paint`, `on_event`, `accessibility`).
   - Single-pass multi-child constraint layouts (`form` / `field` shared label column, `aspect_fit`) work natively without multi-frame feedback loops.
   - `hosted(&rc_widget)` mounts any `plico_renderer::Widget` (such as `TerminalWidget` or `EditorWidget`) directly inside the tree without a single-slot `SurfaceSource` wrapper.
   - `widgets::glass_surface` and `widgets::cloth_surface` reuse the shared backdrop optics inside retained tree layouts.
   - `web_view(resource).show(ui, children)` places a native browser from the retained layout, including ancestor clipping, overlay coverage, and directional Tab handoff. The window host owns the browser and keeps its page state when the slot is hidden.
5. **Compile-Time Discipline**
   - Core reconciliation (`prepare_slot`, `commit_new_slot`, `enter_parent`, `leave_parent`) and Taffy layout (`TaffyLayout`) are non-generic to avoid monomorphization bloat.

## Component identity

Use `#[component]` on reusable UI functions or methods that declare widgets.
The macro gives each call a namespace for its direct widget keys and local
state. This prevents a helper used at two call sites from declaring both
instances under the same component identity. Children keep their normal layout parent, so a component can declare
several siblings:

```rust
use plico_tree::prelude::*;

#[component]
fn readout(ui: &mut Ui<'_>, label: &str, value: &str) {
    text(label).weight(650).show(ui);
    text(value).show(ui);
}
```

Call `readout` at different source locations for independent instances. In a
loop, give the item container a stable business key before calling the
component. Widget builders create their usual keys at `.show()` through
`#[track_caller]`. Plain Rust helpers for styles or single builders can stay
unannotated.

## Formatting owned builders

Mark a declaration with `#[rustfmt::skip]` and run `plico fmt`. The
formatter identifies a mutable `Ui` parameter, including qualified paths and
explicit lifetimes. It keeps short chains inline and packs long chains across
continuation lines. When a wrapped `.show(ui, |ui| { ... })` or
`.show_children(ui, |ui| { ... })` has room, the closure body indents from
the method line and its closing brace returns to that line's indentation.
At narrower widths the closure can keep the builder's base indentation. If
the argument list wraps before the closure, its opening line determines the
block indentation. Moving a children block keeps the interior of multiline
strings, block comments, and macro invocations intact.

```sh
cargo run --locked --profile ci -p plico-cli -- fmt crates/plico-tree/examples/gallery.rs
cargo run --locked --profile ci -p plico-cli -- fmt --check
```

Use `--width` to set the line budget for Plico's packing pass. It includes
indentation and any suffix after a packed argument list. If moving a children
block would exceed that budget, it stays at the builder's base indentation.
Ordinary Rust follows rustfmt and the repository's rustfmt configuration.

## Picture replacement

Add `.content_transition()` to an image, SVG or icon to animate changes at
the same declaration site. The renderer fades the outgoing artwork and fades
in the replacement. Icons also scale around their center when motion is
enabled. The retained widget samples the shared content spring through
paint-only deadlines. Use `.aria_label(...)` for meaningful artwork; the
accessibility tree exposes the current name throughout the transition.

To move the same photo between views, attach one `SharedImage` handle to
the destination builder with `.shared_element(&handle)`. An image's
`.show_id(ui)` returns the source identity for
`handle.start_from(ui, source, dimensions, spring)`. Call `retarget`
to reverse a move or animate a change to the active picture's layout.
The handle uses the last presented crop and preserves spring velocity on
reversal. The destination owns hit testing. The moving photo paints above
ordinary window content until it reaches the destination’s clip.

## Backdrop effects

`backdrop_blur(options).show(ui)` applies a uniform blur.
`scroll_edge(side, options).show(ui)` fades from the configured edge to
the original scene. Both sample previously painted content within the same
window. Declare the backdrop between its background and any sharp foreground
content. Set size, position and radius with the regular box style methods.

## Tabs and segmented choices

`tabs(&mut selected, labels).show(ui)` and `segmented(&mut selected, labels).show(ui)`
take a selected index. The selected item is the group's Tab stop. Arrow keys move
focus and selection together, skip disabled items, and wrap at the ends.
Use `.aria_label("…")` to name the group and `.fill_equally()` when the labels
should share the available width and truncate independently.

## Vector drawing and paint-only animation

Use `canvas(state, paint).size(width, height).show(ui)` for a vector surface.
The paint function receives the current logical size, frame time, and reduced
motion preference. It writes into a reusable `plico::drawing::Drawing` buffer.
Returning `true` schedules another paint while the canvas is visible. For a
finite animation, return `false` after drawing the settled frame. The tree uses
state equality to keep the existing scene when a declaration has unchanged
inputs.

Use `tabs(...).show_custom(ui, track, style_item, content)` when a tab list needs
custom visuals. The selection builder handles keyboard navigation, focus, and
the tab-list semantics.

## Keyframes and presentation

`ui.keyframes(frames, options)` uses the host clock and keeps playback at the
call site. A new `options.run` starts from the current sample. Keyed scopes
give repeated declarations independent playback. Reduced motion completes
movement sequences and keeps them settled until a new run.

Use `.translate(x, y)` and `.scale(factor)` on a row or column to move or
uniformly scale its retained subtree. The transform is applied around the
center after layout, and the scene, pointer hit regions and accessibility
bounds use the same placement. The node's local scene can be reused while its
presentation changes.

Use `.show_animated(ui, animation, children)` to animate changes to translation
and uniform scale on the source's frame clock. The first frame uses the
declared placement. Later target changes retarget from the current sample.
Motion frames reuse the local scene and layout, while hit testing and
accessibility geometry follow the presented placement. Reduced motion applies
the target immediately.

## Chart layout and inspection

`plico_tree::chart::plot(axes).show(ui, |ui, area| { ... })` measures axis
labels alongside the drawing cell. Axis ticks and marks share normalized
coordinates with `plico::chart`, with the y-axis increasing upward.
Use `point` and `rect` for retained marks, and a canvas for line, area, or
sector geometry. `inspect` adds normalized pointer events and can enable
keyboard inspection without changing the plot layout.

## Historical Declaration Performance

Release measurements for `bench_tree` and the former v1 `memo_probe`. The current
`bench_tree` also covers the formatting and independent-tree workloads.

| Scenario | Plico v1 (`memo_probe`) | `plico-tree` (`bench_tree`) | Speedup |
| --- | ---: | ---: | ---: |
| 100 rows (300 nodes) | 87.5 µs | **9.15 µs** | ~9.6× |
| 1,000 rows (3,000 nodes) | 651.5 µs | **90.62 µs** | ~7.2× |
| 10,000 rows (30,000 nodes) | 8,170.2 µs | **666.00 µs** | ~12.3× |
| 10,000 rows `memo` (unchanged) | 755.1 µs | **0.049 µs (49 ns)** | ~15,400× |

- Clean frames with persistent Taffy + per-`WidgetPod` layout & local `Scene` paint caches: **`layout_runs == 0`, `paint_runs == 0`**.
- Hover/focus changes repaint only the affected widget pod (`layout_runs == 0`).

## Migration Status

### Migrated onto `plico-tree`
- **Root examples**: `examples/counter.rs`, `examples/window_resize.rs`, `examples/materials.rs`, `examples/web_view.rs`
- **`plico-tree` examples**: `bench_tree`, `counter`, `framebank` (full media library showcase), `gallery` (5-page component gallery)
- **Widget kit (`crates/plico-tree/src/widgets/kit.rs`)**: composed controls (`panel`, `stat`, `tag`, `chip`, `avatar`, `radio`, `tabs`, `breadcrumbs`, `empty_state`, `toolbar`, `sidebar`, `accordion`, `tree_item`, `table_header`, `table_row`, `select`, `popover`, `toast`, `split_pane`, `skeleton`, `stepper`) + `progress`, `segmented`, `collapsible`, `hosted`
- **Inline feedback**: `alert`, `badge`, and `notification` use the shared theme `Tone`. Use `aria_log` on a container of keyed messages to announce appended entries without replaying earlier ones.
- **Desktop apps**:
  - `apps/services-demo` (`TreeServiceApp` + `TreeServiceView`, 3/3 integration tests passing)
  - `apps/launcher` (autofocus, IME preedit/commit, keyboard navigation, scroll reveal, 5/5 integration tests passing)
  - `apps/terminal` (`hosted(&self.terminal)` directly inside `column()`, zero `SurfaceSource`)
  - `apps/backend-settings` (routed workspace + virtual clock + animations, `nsh`/`fltk` test shells disabled, 4/4 tests passing)
  - `apps/signal-desk` (Liquid Glass system monitor + dynamic SVG charts + modal settings, 4/4 tests passing)
  - `apps/framebank` and Stillroom (production library and image workspace entry points)
- **Gallery examples**: The standalone `cloth-gallery` binary uses the retained tree for window display, scripted screenshots, and MP4 recording. `code_editor` and `zoom` embed the existing framework editor through `hosted()`. The zoom example continues to use `ZoomSource` for layout, pointer coordinates, accessibility bounds, and IME geometry.
- **Android**: `apps/android-counter` (shared tree, WGSL surfaces, and host wake deadlines)
- **Split-WASM Counter**: the guest sends typed widget declarations, and the resident web host renders them using `plico-tree`.
- **LVGL demos**: the SDL Counter and ESP32-P4 firmware declare owned builders. LVGL retains native objects by `NodeId` and performs layout and drawing.
- **Tooling**:
  - `plico fmt` supports `#[rustfmt::skip]` functions taking `&mut Ui` without `#[component]`
  - The Bun text editor and filename fixtures use the retained text control with the shared `TextBuffer` editor. The suites cover Unicode selection, multi-click and drag selection, IME composition, and inline rename commit/cancel.
  - The Bun slider and switch matrices use `TreeTester` through the native test addon, including both slider orientations, disabled controls, and captured drags beyond the track.
  - `plico new` generates a `plico-tree` starter app with `PreviewScenario::render_tree`

### Remaining v1 Targets (Coexisting Cleanly)
- `apps/gallery` (legacy 28-page showcase + Bun Gallery suite)
