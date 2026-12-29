# Invalidation and reuse audit

Historical baseline from the Linux working tree based on `ea5b15ff`, including the local
window presentation changes. The probes exercise the retained tree through
TreeTester. They measure work counts, with no GPU, wall-clock timing, native
event loop or application-specific memo boundaries.

```sh
cargo run --locked --profile ci -p plico-tree --example invalidation_audit
mise run test:rust -- -p plico-tree --example invalidation_audit
```

The example now runs the repaired paths. The original findings below are
retained for comparison. See [verification](#verification) for current results.

## P0 — Table rows disappear past the first window

One column, 180 DIP requested body height, a button per item, no selected row.
Send a pixel wheel event at the actual scrollport center, verify that the
reported maximum offset was reached and check the last button's exposed
semantic bounds against the scrollport. Row heights differ across controls.
Compare reachability and declarations, not absolute distance between controls.

| Rows | each initial calls / last visible | data_table initial calls / last visible | outline initial calls / last visible |
| ---: | --- | --- | --- |
| 40 | 12 / yes | 40 / yes | 40 / yes |
| 41 | 12 / yes | 30 / no | 41 / yes |
| 1000 | 12 / yes | 30 / no | 1000 / yes |

In `plico-tree/src/widgets/data_table.rs:625-636`, the table takes a slice
around the keyboard cursor. The scrollport at line 803 sees only that slice,
without spacers for the omitted rows. Its maximum offset fell from 1128 to 808
DIP at 41 rows and stayed at 808 for 1000 rows. Scrolling cannot move the
cursor window. Changing the constant would move the bug.

Share the measured-row window used by `virtual_list.rs::variable_rows`.
Keep one scroll owner, pass the keyboard cursor as a reveal request only when
navigation changes it, and retain absolute row indices and business keys.
Test wheel, scrollbar, End/Home, PageDown, reverse scroll, changing heights,
header rows and selection after reorder. Include the 40/41 boundary.

## P1 — Work scales with rows outside the viewport

- `CollectionBody::show_outline` at line 825 declares every expanded row.
  Both outline controls use it. The table above measures the single-column
  outline only. A stable hierarchy generation skips some model work but does
  not limit the number of row callbacks. Reuse the same window after flattening.
- `CollectionController::outline_items` clones the expanded items on queued
  actions. `row_top` sums preceding heights and `page_target` scans again from
  zero. Reuse a height index, and resolve keys lazily. Preserve full-model
  search and selection even when target rows are unmounted.
- `ScrollWidget` shifts every direct child origin on offset changes
  (`scroll.rs:330`). Paint clipping and indexed hit testing cannot eliminate
  that loop. Measure direct children separately from one content column and
  virtualized rows before changing the coordinate model.

## P1 — Dirty flags and frame scheduling

A single state update followed by 100 virtual clock steps of 10 ms each.
The first metric counts layout runs reported for the change frame. The second
counts subsequent calls to the root view's show method. Neither measures text
shaping or GPU work.

| Change | Layout runs | Further declarations |
| --- | ---: | ---: |
| Row background color | 0 | 0 |
| Grid background color | 2 | 0 |
| Row radius, no clip | 2 | 0 |
| Row width, positive control | 2 | 0 |
| animated_number 12 to 13 | 0 | 77 |
| numeric_text 12 to 13 | 2 | 0 |
| Spinner | 0 | 0 |
| Net image arrival | 2 | 18 |
| Same arrival with reduced motion | 2 | 18 |
| Ready image without arrival timestamp | 2 | 0 |

- `style.rs:119` invalidates layout on every BoxStyle difference. Grid and
  `image.rs::update_raster_style` independently repeat that policy. Flex
  has a narrower color path at `flex.rs:672`. Share a classification of
  geometry, paint, placement, clipping, input and semantics. Keep coverage
  changes, native view occlusion and focus hit regions correct.
- `source.rs:227` promotes a declaration animation request to a view rebuild.
  `animated_number.rs:183` rebuilds the reels during interpolation.
  `numeric_text.rs:179` schedules repaint on the node. Preserve place-value
  semantics and move only sampling into retained paint. The two controls have
  different visual contracts. Memoized siblings may already skip work.
- `image.rs:599-611` samples opacity in show. The same 180 ms fade runs under
  reduced motion. Decide the desired opacity policy separately from moving
  sampling into paint, as in `picture_motion.rs`. Test a late frame, an
  interrupted replacement and a cache hit.
- `liquid/slider.rs:67-80` animates a layout width and `mobile/wheel.rs:197-249`
  formats all 201 year labels and day labels or all hour and minute labels
  before rendering the visible range. These are source findings. Profile
  actual dragging before assigning a time budget.

## Resource and backend boundaries

- `image.rs:286,405-426,620-648` compares encoded assets by storage identity
  and decodes synchronously on mount or source change. Reusing an Arc helps
  while mounted. Virtual eviction loses the per-node decode. A host can already
  use `plico-netimage/src/loader.rs` for bounded decoded resources. Test a
  cold and reverse scroll with decode and upload counts before adding another
  cache. Keep source limits and distinguish target sizes and versions.
- `plico-wgpu/src/scene.rs:3108-3167` exposes sparse instance patches and a
  partitioned fragment path to view targets. Native window preparation
  (`window.rs:966`) and browser planning (`web.rs:87`) take different paths.
  The local presentation strategy explicitly passes `updates: None`.
  Damage, replay runs and preserved pixels still work independently. A
  view-target microbenchmark cannot establish native upload savings. Compare
  uploaded bytes, changed draw ranges and GPU time on real windows before
  attempting to reuse slots across culling, batching or buffer rotation.
- The 64 KiB direct stream and the sparse baseline do not overlap today.
  An instance occupies 176 bytes and the baseline requires at least 512
  instances. Do not disable the integrated-GPU path based on branch order.
- Web skips acquisition on unchanged plans. iOS pauses the display link
  between requests. Android and iOS call the common window presenter.
  Browser and mobile findings are source-only. One-shot PNG rendering creates
  a renderer, but capture sessions have their own retained path.

## Existing guards and limits

The widget, legacy, renderer and runtime boundaries, default dependency
budgets and independent release linkage checks passed. Linux/Windows/macOS
default desktop package counts were 351/258/241 against 370/273/255.
These are dependency graph counts. They do not establish cold build latency.
The linkage suite checks a finite set of variants. The desktop suite also
includes an allocation probe. Neither guards table reachability or declaration
frequency across the widget families above. Promote each repaired case to the
corresponding interaction or incremental suite with a positive control.

## Verification

With the same wheel input, all four lists reach their last row for 40, 41
and 1,000 items. For 1,000 items the initial cell callback counts are 12
(each), 17 (table), 13 (outline) and 12 (outline table). These include
measurement passes. The outline still flattens expanded model data when the
hierarchy changes. Selection and prefix search can visit offscreen keys
without cloning the whole flattened list. A measured list already at the end
follows corrections to the estimated extent unless a scroll request takes priority.

Changing grid background color or unclipped row radius now runs zero layouts.
Width still runs two. Coverage changes and clip geometry stay conservative.
The number and network arrival examples now make zero subsequent declarations
over 100 ticks. The probe checks a running paint with no layout at 50 ms and
settlement by one second. Network arrival still lays out the initial replacement.
Use PaintCx::sample_animation for retained visual channels. Geometry and
structural transitions may still need declaration frames.

Tree::trim_image_cache drops reusable decodes and parsed SVGs. The raster
cache holds up to 256 entries and charges encoded bytes plus RGBA against
32 MiB. Source storage stays alive with the entry and the size limit is part
of its identity. Equal bytes allocated independently can miss. Network SVGs
use a separate restricted parser with 32 entries and 4 MiB of source bytes.
Neither limit measures total process memory. Mounted images, scenes and GPU
resources have their own references. First decode remains synchronous.

### Native window upload experiment

Linux X11, Vulkan, GeForce RTX 5080. One 1280×800 window, 4,000 disjoint
quads, alternating the color of one middle instance or all instances.
Each case discards 20 frames and records 120 successful presentations.
Values are medians of three alternating runs' medians. Each pair shows
baseline → experimental. Present measures CPU wall time around present,
including retries, and does not measure GPU completion or display latency.

| Damage | Edits | Upload bytes | Upload µs | Prepare µs | Present µs |
| --- | --- | ---: | ---: | ---: | ---: |
| Off | One | 704000 → 176 | 35.98 → 23.44 | 190.98 → 195.34 | 1549.68 → 1643.77 |
| Off | All | 704000 → 704000 | 30.97 → 47.05 | 187.40 → 190.86 | 1628.52 → 1704.52 |
| On | One | 352 → 352 | 4.15 → 3.03 | 1.22 → 0.89 | 1421.63 → 1382.94 |
| On | All | 704000 → 704000 | 30.84 → 46.74 | 184.80 → 188.25 | 1687.77 → 1753.69 |

Damage already reduces sparse edits to one instance plus other uploads.
Comparing the final stream saves bandwidth when damage is disabled, but
adds overhead on dense edits. Keep the default renderer unchanged. This
does not test upstream propagation of dirty ranges or integrated GPUs.

Reproduce in a disposable checkout with an X11 display. The patch is only
valid for this single-root, stable-buffer experiment. It compares against
one thread-local copy, falling back to a full write on a changed first
instance or length. Never use this patch for general rendering.

```sh
cargo build --locked --release -p plico-wgpu --features vulkan-presentation --example instance-window
cp target/release/examples/instance-window /tmp/plico-base
git apply scripts/experiments/instance-window.patch
cargo build --locked --release -p plico-wgpu --features vulkan-presentation --example instance-window
cp target/release/examples/instance-window /tmp/plico-incremental
git apply -R scripts/experiments/instance-window.patch
for run in 1 2 3; do /tmp/plico-base && /tmp/plico-incremental; done
```

## Spatial damage and opaque coverage

The damage tracker shares a frame-local index between occlusion and atomic
replay expansion. Groups of 32 entries carry union bounds and a bit mask
of opaque covers. The allocation is reused. There is no persistent tile
hash or assumed identity across frames. GPU draw selection retains its own
prepared-draw index because its entries are not scene command indices.

Only unchanged, root-level, axis-aligned opaque solid rectangles following
the last edit can remove a whole damage rectangle. Exclude the AA fringe,
clip-strip repairs and backdrop readers. An insertion or deletion requires
a matched suffix. A new or resized target always redraws. Keep the original
fixed point for intersecting text, strokes, fragments and effect dependencies.

Linux Vulkan on RTX 5080, Release, 1280×800, offscreen, baseline 1a3d7664.
Run the system-monitor 7dc09d0 dashboard with deterministic resource history
(60 points, advance once per 12 ticks), and the Plicowarden 469369b
memory_probe preview vault with its repeated items and 60 DIP wheel sequence.
Use the app's own settings overlay for Settings. Cover is a separate stress
control with a final opaque rectangle extending four pixels past the screen,
removed at frame 40. Render 48 ticks of 16 ms per case at 1×, with damage
enabled and PLICO_GPU_TIMER=1. Compare five alternating pairs of runs.
All 1,440 pairs of readback hashes matched.

| Case | Damage CPU µs, before → after | Mean damage %, before → after | GPU µs, before → after |
| --- | ---: | ---: | ---: |
| Monitor charts | 2.72 → 2.68 | 30.94 → 30.94 | 8.18 → 8.19 |
| Monitor settings | 8.70 → 5.45 | 62.05 → 62.05 | 34.87 → 34.80 |
| Monitor cover | 2.75 → 2.64 | 30.94 → 0 | 7.90 → 5.39 |
| Vault scroll | 11.88 → 12.28 | 64.27 → 64.27 | 36.97 → 36.79 |
| Vault settings | 12.97 → 13.15 | 47.70 → 47.70 | 36.23 → 36.22 |
| Vault cover | 12.05 → 12.11 | 64.27 → 0 | 18.76 → 5.34 |

CPU measures PreparedScene::update_damage in isolation, replaying the 48
prepared frames eight times per batch, taking the median of 14 batches
after two warmups, then the median across runs. GPU timestamps and damage
use the median of run means over frames 1–39. These are not FPS or device
utilization figures. Normal scrolling showed a small CPU cost and no clear
GPU benefit. A second variant excluding atomic ink contained in a single
scissor at index build time did not consistently recover this cost.
