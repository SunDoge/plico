# Plico Tree (`plico-tree`) — Owned Builders & Open Retained Widget Tree

`plico-tree` is Plico's v2 UI core: an **immediate-mode declaration API with owned value builders**, **compile-time component identity**, and an **open, hierarchical retained `Widget` tree** rendered directly through `plico-wgpu`.

## Design Pillars

1. **Owned Value Builders (Zero Borrow Lifetimes, Zero `Drop` Submission)**
   - Widgets are plain owned values (`column()`, `row()`, `grid()`, `text()`, `button()`, `switch()`, `checkbox()`, `text_input()`, `slider()`, `scroll()`, `modal()`, `form()`, `field()`, `aspect_fit()`, `bitmap()`, `svg()`, `icon()`, `hosted()`, plus composed `badge`, `progress_bar`, `segmented`, `collapsible`).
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
6. **On-demand binding**
   - Keep optional decoders, editors and platform integrations reachable only from the constructors or setters that opt in. See [On-demand binding](#on-demand-binding).

## Frame clocks

Desktop apps use `plico_desktop::run_tree` or `run_tree_with_services`. A custom
window host can use `TreeSource::for_window(view, &options)` for the same system
clock and transparent background handling. For a virtual clock or a checkpoint
extension, use `TreeSource::with_clock`. Reserve `TreeSource::new` for static
captures. It leaves logical time at zero.

## On-demand binding

A plain `tag("Ready")` should link a label and its container. Calling
`.removable()` also binds the localized close button and its SVG icon.
Keep the callback and its data together. A boolean checked in a shared
`show`, `update` or `paint` method can leave both branches reachable by the
linker even if no caller enables the option.

- For optional icon children, bind `plico_tree::widgets::BoundIcon::new(asset)`
  in the setter and call its `show` method at the original child position.
  For other operations, prefer a typed function pointer or an existing
  service interface. Keep the binding local to the component.
- Bind by capability, independently of transient state. A checkbox needs its
  check mark even when initially unchecked. A switch never needs that mark.
  On a retained node, update the binding and invalidate stale caches when
  the source changes or disappears.
- Preserve dynamic behavior such as toolbar overflow and image format detection.
  Use Cargo features for optional dependencies or backends shared by a product.
  Link-time pruning alone does not remove dependencies from Cargo's build graph.
- A composite control can bind a material once with `BoundGlass::new` and
  pass it down with `.bound_material(...)`. Shared paint methods dispatch
  through that binding. Transparency preferences can temporarily suppress
  drawing without losing the binding. A matched transition keeps its source
  binding until the last frame even if the original node is gone.
- Keep optional work reachable only from sites that enable it. For example,
  `.inline_links(...)` supplies the link target and layout callbacks.
  Returning to a plain or formatted label must remove the previous targets.
- Keep thin forwarding helpers generic when creating a trait object would
  retain unrelated capabilities. For example, `testing::draw_frame` takes
  `&mut (impl FrameSource + ?Sized)` so a concrete source can link only the
  render path and callers with an existing trait object can still pass it.
  Building a full `FrameSource` vtable just to draw one frame can also pull in
  snapshot serialization. The `text_frame` and `stored_frame` probes check
  both sides of this boundary.

On Linux, run `python3 scripts/check-widget-linkage.py` with GNU `nm` available.
It links separate release probes so enabled controls cannot mask dependencies
of plain controls. Add a lightweight case and a positive control when introducing
a new expensive capability. Check behavior separately with the widget tests.
The script also drives full CPU frames to catch code referenced by retained
painting or layout. GPU hosts use WGSL themselves, so their binaries cannot
isolate widget shader dependencies. Test desktop host bindings separately
with `python3 scripts/check-desktop-services.py`.

## Retained widget updates

Inside `plico-tree`, a widget with a unit response can classify its inputs once
in its `WidgetSpec` implementation. For example, the inset shadow uses

```rust,ignore
retain_fields!(Self {
    STYLE => style;
    PAINT => shadow;
});
```

`STYLE` delegates to `BoxStyle::update`. Changes to `shadow` only invalidate
paint. Use `SYNC` for event data that must be current but changes no cached
output. The macro checks for missing fields at compile time. A separate
retained widget type can keep gesture and animation state across updates.

For visual motion, keep a `ValueChannel` on that widget. During paint,
`cx.sample_animation(&mut channel, target, timing)` reads the host clock,
respects reduced motion and requests another paint while the value moves.
Use a declaration-time animation if the value affects layout.

## Explicit derived data

Use `ui.derived` for expensive data such as a sorted index. Use `ui.memo` to
skip declaring a subtree. Both are scoped to the component call site.

```rust
#[component]
fn rows(ui: &mut Ui<'_>, names: &Versioned<Vec<String>>, descending: bool) {
    let order = ui.derived((names.revision(), descending), || {
        let mut order: Vec<_> = (0..names.get().len()).collect();
        order.sort_by_key(|&i| &names.get()[i]);
        if descending {
            order.reverse();
        }
        order
    });
    // Names are unique in this example. Use a stable record ID in an editable list.
    each(order.as_slice())
        .key(|&i| names.get()[i].as_str())
        .item_height(32.)
        .show(ui, |ui, &i| {
            text(names.get()[i].as_str()).show(ui);
        });
}
```

Call `names.update(|v| v.push(name))` to change the revision. A new source
also has a fresh revision. Interior mutations through a shared reference
are invisible. Updates do not schedule frames. Include every input to the
calculation in the dependency. Comparing a revision is constant time,
while comparing an entire collection can still be linear.

The result is an `Rc<T>`. A hit shares the same value. Replacement or unmount
drops the site's reference. Keep IDs or indices in the cache when rows contain
sensitive data. Use `ui.keyed` for multiple instances at one call site.

## List cost checks

- `python3 scripts/check-widget-linkage.py` requires GNU nm and strip. It checks
  decoders, glass effects, text links and stored state. Only the animated
  list probe should pull in the animation channel among the list probes.
  The script writes stripped sizes and capabilities to
  `reports/widget-linkage.json`. The budget for 15 additional fixed list sites
  is 128 KiB over one site in the same build.
- `cargo run --locked --release -p plico-tree --features plico-text/system --example allocations`
  checks zero allocation on a warmed derived result with 10,000 entries.
- Build `bench_each` in both revisions with the same toolchain and features.
  Save each executable in its own directory. Run
  `python3 scripts/compare-core-probes.py BEFORE_DIR AFTER_DIR --each`
  for alternating runs on one CPU. Compare median and P95 times for mount,
  resize, forward and reverse scrolling. The grid alternates between seven and
  eight columns and scrolls four rows per event. The report measures CPU work
  through Scene construction. GPU submission and display latency are outside
  the probe.

## Component props and state

For complex components, group the inputs for one declaration in a named
`Props<'a>` struct. Borrow labels, slices, and other data from the caller.
Simple controls can take arguments directly. Keep interaction state in an
ordinary Rust struct and return a typed response so the caller can handle
navigation and service calls.

```rust
use plico_tree::prelude::*;

struct DisclosureProps<'a> {
    label: &'a str,
    details: &'a str,
}

#[derive(Default)]
struct Disclosure {
    expanded: bool,
}

impl Disclosure {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>, props: DisclosureProps<'_>) -> bool {
        if button(props.label).show(ui).clicked() {
            self.expanded = !self.expanded;
        }
        if self.expanded {
            text(props.details).show(ui);
        }
        self.expanded
    }
}

fn disclosure(props: DisclosureProps<'_>) -> impl Component<Response = bool> + '_ {
    component_view(move |ui| {
        ui.local(Disclosure::default, |state, ui| state.show(ui, props))
    })
}

#[component]
fn details(ui: &mut Ui<'_>, message: &str) {
    disclosure(DisclosureProps { label: "Details", details: message }).show(ui);
}
```

Only `Disclosure` lives across declarations. The caller can pass fresh props
on every frame. `ui.local` adds no layout node, retains state across memo hits,
and drops it when the site disappears from a redeclared parent. Wrap repeated
instances in `ui.keyed(item.id, |ui| ...)`. To keep the state after leaving
the page, store `Disclosure` in the caller and call `self.disclosure.show(ui, props)`.

For a small `Copy` value, `ui.local_value(false, |checked, ui| checkbox("Enabled", checked).show(ui))`
uses the same slot and lifetime. Choose `ui.local` if initialization allocates
or should run only on mount.

[Sakuga controls](../crates/plico-sakuga/README.md) are an optional example of this pattern.
They borrow application state and retain their own motion at each mount.

## Component identity

Import `#[component]` from `plico_tree`. Its expansion lives in
[`retained_component.rs`](../crates/plico-macros/src/retained_component.rs).

A reusable component implements `Component`. Use `component_view` to return
one from a function, then call its `.show(ui)` method in a declaration marked
`#[component]`.

```rust
use plico_tree::prelude::*;

fn readout<'a>(label: &'a str, value: &'a str) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        text(label).weight(650).show(ui);
        text(value).show(ui);
    })
}

#[component]
fn dashboard(ui: &mut Ui<'_>) {
    readout("CPU", "30%").show(ui);
    readout("Memory", "60%").show(ui);
}
```

Leaf builders such as `button`, `text` and `text_input` also implement
`Component`. Use `.child(component)` to compose a single child before
borrowing the UI. For example, `row().child(button("Save")).show(ui).inner`
returns the button response. The row and button use the same mount path as
the closure form, with no extra layout node. The child builder is evaluated
eagerly. Use `.show(ui, |ui| ...)` when construction depends on the child
context, should be lazy, or needs multiple declarations.

Bind an immediate update to a component before mounting it when the only
response you need is activation. For example,
`row().child(button("Save").on_click(|| state.save())).show(ui).inner`
reports whether the user clicked Save. For custom button content, use
`button_base("Save").child(icon(&SAVE)).on_click(|| state.save()).show(ui)`.
Interaction methods on an `InnerResponse` always describe the parent,
and `.inner` carries the child's own result. Use `.toggle_on_click(&mut open)`
for a boolean. Both request a rebuild on activation. The callback runs
during `show`, so it can borrow the caller’s state and need not be stored.
Mount the button directly to inspect the full `Response` instead.

Use `plico_tree::widget::prelude::*` for custom widget implementations
and `plico_tree::testing::prelude::*` for headless view tests. The latter
includes the view prelude, test harness, virtual clock, and host event types.
A custom container can implement just `Widget::taffy_style` to lay out its
children using the shared layout tree. The default `Widget::paint` draws
those children in declaration order. Override `layout` or `paint` independently
for custom layout or painting, and call `cx.paint_children(scene)` from a
custom paint method when the children should appear.

The macro gives builder mounts and retained hooks a compile-time identity scope.
Component values acquire that identity when mounted, including components
stored in variables. Unannotated declarations fall back to sibling order.
Its children keep their layout parent and ordinary node identities. In a
loop, use a business key on the item container or wrap the mount in
`ui.keyed`.

Built-in factories such as `panel`, `stat`, `chip`, and `empty_state` return
components. Mounts preserve the response type, so
`chip("Pinned", selected).show(ui)` returns whether the chip was clicked.
The mobile switch and toast viewport also use component mounts.
Inside a `#[component]` function, call a drawing helper directly as
`draw(ui, props)` or `self.show_details(ui, props)`. The macro scopes free
functions receiving `ui` and methods named `show` or `show_*` taking `ui`
first. Use `component_view` when a factory must return a component for a
caller to mount later.

## Failed declarations

`TreeSource` rejects duplicate sibling keys and declarations that keep requesting
another pass. Fallible frame APIs report the error before encoding the frame.
A host service receives its queued commands only after the declaration settles.
If a pass fails, commands from its pending batch are discarded. Application state
mutated during a declaration remains application-owned.

## Form accessibility

Use `.show_id(ui)` to get the mounted identity of a caption and control.
`ui.labelled_by(control, caption)` updates the accessible name and lets the
caption focus the control or activate a checkbox. `ui.described_by` and
`ui.error_message` accept node IDs or text for assistive technology.
`ui.set_invalid` controls when error messages are exposed. These declarations
follow the scope that owns them, including when a memoized scope is reused.

## Attached popovers

Use `anchored_popover` for a panel with its own button or `popover_at` to
attach it to an existing node. Declare the panel next to the anchor so its
controls follow the anchor in Tab order. The panel observes the anchor's
presented rectangle, and `.attached_origin()` keeps the resolved attachment
point fixed when scaling, including when the panel flips at an edge.

## Routed pages

`plico_tree::Router` combines typed navigation history with retained page
presentation. Declare the active page with `router.show(ui, ...)` and apply
navigation actions returned by the page afterwards. Set a page title through
the history for accessibility. Wire `router.handle_key_event` into the view's
unhandled-key hook and `router.back_gesture` into `TreeView::on_back_gesture`
to support platform Back. Nearby visited pages keep their local state and
restore their focus when revisited.

## Selection groups

Use `segmented` for mutually exclusive choices and `toggle_group` to join
independent toggle buttons and momentary actions. A toggle group owns one Tab
stop and remembers its focused item. Inside a toolbar, the toolbar owns the
horizontal arrow order. For equal-width custom segments, set the width on the
track passed to `show_custom`.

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
cargo run --locked --profile ci -p plico-cli -- fmt crates/plico-tree/examples/owned_children.rs
cargo run --locked --profile ci -p plico-cli -- fmt --check
```

Use `--width` to set the line budget for Plico's packing pass. It includes
indentation and any suffix after a packed argument list. If moving a children
block would exceed that budget, it stays at the builder's base indentation.
Ordinary Rust follows rustfmt and the repository's rustfmt configuration.

## Container presentation

A flex container's `.opacity(...)` composites its content and children as one
group within the surrounding clip. Use `.show_animated(ui, animation, children)`
to animate changes to `.translate(...)`, `.scale(...)` and `.opacity(...)`.
The first declaration appears at its target. Later frames reuse local drawings
while sampling the transform and opacity, and keep layout in logical pixels.

For independently timed tracks, pass snapshots of application-owned
`Animated` values to the flex builder. For example, keep `offset` and `fade`
in your view, initialized with `Animated::new(0.)` and `Animated::new(1.)`.

```rust
if button("Move").show(ui).clicked() {
    let span = std::time::Duration::from_millis(180);
    self.offset.retarget(ui.now(), 80., span, Easing::EaseOut);
    self.fade.retarget(ui.now(), 0.6, span, Easing::Linear);
}
row()
    .live_pose(LivePose { x: self.offset, ..Default::default() })
    .live_opacity(self.fade)
    .show(ui, |ui| {
        text("Moving").show(ui);
    });
```

Use the flex builder's `.show`, `.show_id` or `.show_animated` to install the
tracks. Reuse a snapshot on multiple containers to synchronize them. Submit
another declaration when retargeting. Intermediate frames sample the host
clock without rerunning the view. Live translation adds to the base offset,
uniform scale and opacity multiply their base values. Under reduced motion
the spatial tracks snap to their targets and the opacity fade continues.
Removing the bindings restores the underlying presentation.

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

## Layout transitions (FLIP)

Declare the destination once. On a layout change, Plico compares each retained
node's old and new boxes relative to its nearest animated ancestor. It shows the old placement
first, then samples the transition on the host clock. Intermediate frames
reuse the final child layout. Painting, hit testing and accessibility read
the same displayed box.

```rust
let motion = Animation::SNAPPY;
column().width(if expanded { 320. } else { 200. })
    .animate_layout(motion).clip(true).show(ui, |ui| {
        ui.animate_positions(motion, |ui| {
            for (id, label) in rows {
                button(label).key(id).show(ui);
            }
        });
    });
```

- `row`, `column` and `box_` support `.animate_layout(motion)`. The surface
  and clip follow the sampled width and height. Text wraps at the final width
  and retains its glyph proportions. Set `.clip(true)` for a reveal.
- `ui.animate_positions` moves the direct widgets in its closure without
  adding a layout node. The transition includes movement of intermediate layout wrappers.
  A child's explicit `.animate_layout` also animates its bounds.
- Pair `.animate_style` with `.animate_layout` for paint changes such as
  radius, fill and opacity. Use `.animate_style` alone if surrounding content
  must reflow on every frame.
- Stable keys preserve identity within a parent. Inserted widgets appear at
  their destination and removed widgets unmount immediately. Use
  `ui.animated_list` for explicit entry and exit lifetimes.
- Retargeting preserves the current sample and spring velocity. Scrolling
  stays independent. Resize, DPI changes and reduced motion settle immediately.

See Gallery → Motion → Layout + style for a running example.

## Appearance, replacement and shared geometry

Keep the presence site mounted while changing its argument. Initially visible
content starts at rest. During exit the closure still runs and retains its
local state, but its subtree leaves hit testing, keyboard focus and accessibility.
Reopening before settlement reverses the same channels.

```rust,ignore
presence(show_help).slide(0., 12.).show(ui, |ui| {
    text("Press Escape to dismiss").show(ui);
});
animated_content(page).slide(0., 8.).show(ui, |ui, key| {
    text(page_title(key)).show(ui);
});
animated_number(distance).precision(1).grouping(true).font_size(32.).show(ui);
```

Use a copyable business key for content. Build each layer from the closure's
key, including outgoing keys. Only the incoming layer determines the target
size. Keep side effects outside this closure. Number reels align on the
decimal point and expose a single formatted label to assistive technology.
Precision is capped at 16 decimal places. Gallery's Liquid Glass Tabs
demonstrates variable precision and a moving unit suffix.

For a shared element, put `.matched_geometry(item_id)` on a row or column
on each page. Give each element a unique ID within its window. Replace the
source with the destination in one frame. The destination starts from the
last presented screen bounds and paints above ordinary containers during
the flight. It owns its content and local state throughout. Radius, corner
smoothing, fill and border interpolate from the last painted surface. Glass
surfaces of the same preset interpolate tint, frost and optical parameters.
Different presets and solid-to-glass changes blend two surfaces in stable
paint order, with a single copy of the children. Reversing between the two
endpoints preserves the blend. Switching to a third unrelated material
during a blend can change the appearance on the handoff frame. Use
`.animate_layout(timing)` to override the default spring. For simultaneous
old and new content use `animated_content`.

## Nested drag gestures

A widget can register for descendant drags with `Widget::gesture_axis` and
set its minimum travel in local DIPs with `gesture_slop`. The primary target
gets the first move. The arena evaluates eligible ancestors from the inside
out, replays the original press through `observe_pointer_down`, and grants
capture to the first handler that accepts the move. A displaced target
receives Cancel. Subsequent direction changes keep the same owner through
release or cancellation. A second contact can promote a child press to a pinch. Implement
`Widget::accepts_multi_touch` to participate. The innermost common eligible
ancestor receives the pair and the original child receives Cancel. The owner
keeps the remaining finger when either lifts and may accept a replacement.
A third simultaneous finger is ignored. Cancellation and focus loss release
both contacts. Native pinch events with an explicit position resolve the
innermost handler there and are suppressed during raw pair capture.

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

For sampled bounds such as a shared-element animation, use
`column().pinned_rect(PinnedRect::new(rest, shown).expect("valid bounds"))`.
Both rectangles are logical `[left, top, width, height]` values in the same
containing block. Uniform resizing keeps the resting layout and carries the
sample's fractional position into paint and hit testing. A changing aspect
ratio can change the layout height.

The placement pass visits the moving subtrees when the frame only changes
transforms. Anchored overlays can require an additional geometry pass to follow
their anchors. `Tree::last_placement_visits()` reports the nodes visited during
the last layout and placement sample.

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
- **Widget kit (`crates/plico-tree/src/widgets/kit.rs`)**: composed controls (`panel`, `stat`, `tag`, `chip`, `avatar`, `radio`, `tabs`, `breadcrumbs`, `empty_state`, `toolbar`, `sidebar`, `accordion`, `tree_item`, `table_header`, `table_row`, `select`, `popover`, `toast`, `split_pane`, `skeleton`, `stepper`) + `progress_bar`, `segmented`, `collapsible`, `hosted`
- **Inline feedback**: `alert`, `badge`, and `notification` use the shared theme `Tone`. Mount a badge with `badge("Synced", Tone::Success).show(ui)`. Use `aria_log` on a container of keyed messages to announce appended entries without replaying earlier ones.
- **Desktop apps**:
  - `apps/services-demo` (`TreeServiceApp` + `TreeServiceView`, 3/3 integration tests passing)
  - `apps/launcher` (autofocus, IME preedit/commit, keyboard navigation, scroll reveal, 5/5 integration tests passing)
  - `apps/terminal` (`hosted(&self.terminal)` directly inside `column()`, zero `SurfaceSource`)
  - `apps/backend-settings` (routed workspace + virtual clock + animations, 4/4 tests passing)
  - `apps/signal-desk` (Liquid Glass system monitor + dynamic SVG charts + modal settings, 4/4 tests passing)
  - `apps/framebank` and Stillroom (production library and image workspace entry points)
- **Gallery examples**: The standalone `cloth-gallery` binary uses the retained tree for window display, scripted screenshots, and MP4 recording. `code_editor` and `zoom` embed the existing framework editor through `hosted()`. The zoom example continues to use `ZoomSource` for layout, pointer coordinates, accessibility bounds, and IME geometry.
- **Bevy**: `PlicoPlugin` renders a `TreeView` into the existing shared-device overlay, using `TreeSource` for layout, input and IME.
- **Android**: `apps/android-counter` (shared tree, WGSL surfaces, and host wake deadlines)
- **Split-WASM Counter**: the guest sends typed widget declarations, and the resident web host renders them using `plico-tree`.
- **LVGL demos**: the SDL Counter and ESP32-P4 firmware declare owned builders. LVGL retains native objects by `NodeId` and performs layout and drawing.
- **Tooling**:
  - `plico fmt` supports `#[rustfmt::skip]` functions taking `&mut Ui` without `#[component]`
  - The Tyle text editor and filename fixtures use the retained text control with the shared `TextBuffer` editor. The suites cover Unicode selection, multi-click and drag selection, IME composition, and inline rename commit/cancel.
  - The Tyle slider and switch matrices use `TreeTester` directly, including both slider orientations, disabled controls, and captured drags beyond the track.
  - `plico new` generates a `plico-tree` starter app with `PreviewScenario::render_tree`

### Application and example migration

Gallery, the Tyle fixtures, the Ratatui host, and the
standalone WASM reader benchmark use retained declarations. The [migration guard](../scripts/check-legacy-v1.py)
checks application, example, and benchmark declarations. Framework crates
still contain the v1 engine, runtime and related integration tests.

### Ordered flows and focus

The tree checks long sibling lists for disjoint monotonic world bounds on
demand. A layout or placement change invalidates the axis. Hit testing can
then binary-search it. Child painting can also skip offscreen rows under a
local clip when all rows have bounded ink. See the
[frame cost experiment](experiments/retained-frame-cost.md) for conditions
and measurements. Prefer virtual lists for large collections.

Call `tree.set_spatial_focus(true)` for arrow-key navigation by geometry.
Widgets and menus handle keys first. The host can translate D-pad input into
the same arrow keys. Standard Tab traversal is unchanged.

### Gallery examples

- [Shortcut capture](../apps/gallery/src/component_preview/shortcut_recorder.rs)
  binds an optional Shortcut. Use `Shortcut::accelerator()` and string parsing
  for persistence. Escape cancels, Delete clears, and Tab leaves the field.
- [Interactive preview](../apps/gallery/src/component_preview/preview_card.rs)
  uses the trigger's mounted ID. Hover or focus opens it after 600 ms.
  The 300 ms close delay allows crossing the gap.
- [Scrub area](../apps/gallery/src/component_preview/scrub_area.rs)
  binds a scalar. The committed pair groups a drag into one undo action.
- [Range calendar](../apps/gallery/src/component_preview/range_calendar.rs)
  and [date range input](../apps/gallery/src/component_preview/date_range_input.rs)
  commit an inclusive range after both endpoints have been selected.
- [One-time code](../apps/gallery/src/component_preview/one_time_code_input.rs)
  uses a single accessible text editor and accepts typing, paste and IME
  commits. Use `.group_size(0)` to hide separators. The string is plain text.
  iOS and Web request one-time-code suggestions from the platform. Plico
  never reads messages. The platform decides whether to offer a suggestion.

### Typography and editor

Use `.break_all(true)` on wrapping text to allow breaks within words. Ellipsis
still requests a single line. For deterministic, plain left-to-right layout
tests, use `TextContext::set_paragraph_engine(Box::new(plico_text::FixedTextEngine))`.
The fixture measures text and caret geometry without loading fonts. It does
not rasterize glyphs or support rich runs and ellipsis.

For a normal hosted CodeEditor, opt into `.minimap(true)` and
`.sticky_scroll(true)`. Attach an `EditorViewport` to each view to read its
snapshot and request a line on the next refresh. Two views sharing a document
can scroll independently. The host schedules a frame after external updates.
These features do not alter diff projections.

`CodeEditorState::set_semantic_tokens` accepts non-overlapping UTF-8 byte
ranges for one document revision. Edits discard stale colors. The editor
keeps line-relative hits for the latest single-line literal query and lazily
indexes ASCII brackets. Matching skips line-local quotes and // comments,
with a 1,000-line and 64 KiB search limit. Sticky scroll uses these bracket
summaries or indentation for Python and YAML. This is a lexical heuristic
with no parser dependency.

### Optional media

[plico-lottie](../crates/plico-lottie/README.md) draws a vector subset into
a Scene at an explicit timestamp. The `capture` feature of plico-audio
exposes `capture::Microphone::start()` on desktop. Start only upon user
request, drain the one-second queue regularly, monitor `dropped_frames()`,
and export PCM with `Sound::write_wav`. The separate level meter and energy
detector accept offline samples and require no device.
