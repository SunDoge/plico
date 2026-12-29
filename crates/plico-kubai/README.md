# plico-kubai

Animated [Kubai Icons](https://github.com/kubai087/kubai-icons/tree/master/packages/rust)
for Plico Tree. Open **Experiments → Kubai Icons** in Gallery to compare the
same six objects across Line, Duotone and Layered. Hover one icon, replay all
three rows, change the styles or toggle the bookmark.

```sh
cargo run --locked --release -p gallery -- --page kubai-icons
cargo run --locked --release -p gallery -- --component icons--kubai
```

## Use an icon

In this workspace, add `plico-kubai.workspace = true`. External applications
can use the same Git revision as `plico-tree`. The wgpu backend enables
`plico-renderer/svg-raster` automatically. Vector consumers can use the icon
crate without pulling in resvg.

```rust
use plico_kubai::{duotone, icon as kubai, layered, line};
use plico_tree::prelude::*;

#[component]
fn actions(ui: &mut Ui<'_>, saved: bool) {
    row().gap(12.).show(ui, |ui| {
        kubai(line::copy()).variant(line::Variant::LineDuo).color(Color::Accent).show(ui);
        kubai(duotone::bell()).aria_label("Notifications").show(ui);
        kubai(layered::bookmark()).selected(saved).square(32.).show(ui);
    });
}
```

- Call named factories such as `layered::folder()` directly. A reference to
  `layered::ALL` keeps the entire family in the executable.
- Give interactive parents ownership of the pointer with
  `.hovered(ui.hover_within())` inside their child closure. Use `.hovered(false)`
  for static artwork. A standalone icon observes hover by default.
- Use `.key(item.id)` in a dynamic collection. Each mount retains its player.
  Animation samples use the host clock, respect reduced motion and request
  repaint only while moving. The last SVG stays available for raster cache hits.
- `.square(24.)` sets the layout and hit box. Leave a little space for Layered
  shadows, which extend another 2.5 units per edge on a 31-unit canvas.
- Line supports `.stroke_width(1.5)` and four styles. Layered supports
  `.variant(layered::Variant::Soft)`, `.semantic_badge()` and `.selected(bool)`
  for toggleable artwork. Set `.badge_color(color)` to override a badge.
- Duotone, LineDuo and SolidTint composite their secondary ink over the
  actual surface. Use `.color(Color::OnAccent)` on an accent button, even
  when the foreground resolves to white. No background hint is required.

## Verify Layered rendering

```sh
mise run test:rust -- -p plico-kubai
cargo run --locked --release -p plico-kubai --example bench_layered
cargo test --locked --release -p plico-kubai --test icons compare_layered_catalog -- --ignored --nocapture
```

The benchmark advances eight icons at 120 Hz with a virtual clock. For each
changed SVG, it times both stock resvg and the optimized renderer in alternating
order. The CSV reports CPU time per changed icon at three raster sizes. Totals
include the shared Tree update and SVG parsing. GPU upload, presentation and
display refresh are outside this measurement.

Layered uses the same `SvgDocument::new` path as any SVG. The renderer recognizes
compatible filters, crops the blur to the painted silhouette plus its margins,
and blurs only alpha before tinting. Other filters use stock resvg. Line and
Duotone generate filter-free artwork and can skip filter analysis entirely.
The opt-in catalog test compares premultiplied RGBA against stock resvg across
six size, time and palette combinations. Run it when changing the filters or
upgrading either dependency.

## Credits

Artwork and animation come from `kubai-icons` 0.36.0. See
[Kubai MIT](Kubai-MIT.txt) and [third-party notices](THIRD-PARTY-NOTICES.txt).
The shared SVG renderer adapts group and blur code from
[resvg 0.48.1](https://github.com/linebender/resvg/tree/68b14c4c3bccdb60344c777406486b54c36ec1a4/crates/resvg/src)
under its [MIT license](../../licenses/resvg-MIT.txt).
