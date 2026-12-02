# MyGO source attribution

`src/motion.rs` follows MyGO's keyed scalar animation channels, analytic spring
parameters, retargeting and reduced-motion behavior. `src/virtual_list.rs`
translates MyGO's sparse 64-row height blocks, bounded business-key anchor
search, fixed/variable row anchor retention, height-cache shifting, follow-end state and programmatic-scroll
distinction; Plico connects them to its own retained declaration, keyed motion
channels and Taffy geometry-feedback paths.

- Repository: https://github.com/egoist/mygo
- Revision: `6bd276dda679449336f68277eaaa988e1fadc54b`
- Sources: `ui/widgets.go`, `ui/motion.go`, `ui/list.go`
- License: `mygo-LICENSE` in this directory.

The exact decimal parser, mixed checkbox and checkbox group, joined action/menu button, and text suggestion fields follow
MyGO revision `74c3f26d8725e839a611e7ce0ef38388a906db20` in `ui/decimal.go`,
`ui/base.go`, `ui/widgets.go`, `ui/feedback.go`, `ui/splitbutton.go`, and `ui/combobox.go`. The segmented time input follows `ui/timeinput.go` and
`ui/datetime_test.go` at the same revision.
The color picker and anchored color well follow `ui/colorpicker.go` and
`ui/color.go` at the same revision.
Chart scales, stacking, the min/max index, plot layout, paths, and selection in `src/chart` follow
`ui/chart/scale.go`, `nonlinear.go`, `time.go`, `stack.go`, `downsample.go`,
`index.go`, `chart.go`, and `shape.go` at the same revision under `mygo-LICENSE`.
The Charts page in `apps/gallery/src/charts.rs` follows `examples/gallery/charts.go`.
The attributed document model in `crates/plico-editor/src/richtext` follows
`ui/richtext/text.go`, `seq.go`, `document.go`, and `commands.go` at the same revision.
The native editor follows `view.go`, `heights.go`, `theme.go`, `paint.go`,
`input.go`, `edit.go`, and `ime.go` from the same directory.
HTML and RTF import and rich clipboard behavior follow `html.go`, `rtf.go`, and `clipboard.go`.
Process-local attachment copying follows `ui/richtext/clipboard.go` at revision
`2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc`.
Markdown exchange follows `markdown.go` and `markdown_parse.go` at the same revision.
Markdown preview selection and delimiter repair follow `ui/markdown/copy.go` and
`ui/markdown/view.go` at the same revision. Table layout and styling follow
`ui/markdown/table.go` and `ui/markdown/theme.go`, including the table/row hierarchy. Inline link activation and
header naming follow `ui/markdown/view.go` and its table-header link test.
Heading and custom block navigation follow `ui/markdown/view.go` and
`ui/markdown/view_anchor_test.go`. Custom link dispatch and external
URL allowlisting follow `ui/markdown/view.go` and `ui/services.go`. Link
context menus follow `ui/markdown/view_linkmenu_test.go` and `ui/menu.go`. Link
tooltip text and description rules follow `ui/markdown/view.go`. Lazy component
previews and pointer passthrough follow `ui/tooltip.go`. Nested quote and
list layouts, heading styles and depth follow `ui/markdown/view.go`,
`ui/markdown/theme.go`, and `ui/markdown/parser/block.go`. Source-controlled
checkboxes and line numbering follow `ui/markdown/view.go` and `ui/markdown/task_test.go`.
GitHub alert parsing and styling follow `ui/markdown/parser/alerts_test.go`, `view.go`
and `theme.go`. The five Octicons paths come from MyGO's `ui/markdown/alert_icons.go`
at the same revision and are subject to GitHub's MIT license, included alongside
the assets in `crates/plico-markdown/assets/alerts/LICENSE`. Definition-order
footnotes and reference navigation follow `ui/markdown/view.go` and `spans.go`.
Desktop menu anchoring, keyboard routing, and AppKit direction follow
`ui/menu.go`, `ui/input.go`, and `internal/darwin/menu.go` at the same revision.
Read-only selection menus follow `ui/menu.go` and `ui/textselection.go`.
The Diff Viewer follows `ui/editor/diffview.go`, `difflayout.go`, and
`diffmodel.go`; its hunk actions follow `diffparts.go`. Annotation placement
and line selection follow `diffside.go`, with edge scrolling from
`ui/editor/input.go`. The histogram comparison uses Apache-2.0 licensed
`imara-diff`, including its source-indentation postprocessing.
The in-place text editor follows `ui/editable.go`, and toggle buttons and their track follow
`ui/toggle.go` and `ui/focusgroup.go`. Toolbar overflow and the virtual grid follow
`ui/toolbar.go`, `ui/gridview.go`, and `ui/dragdrop.go`. Collection touch hold,
scrollport gesture routing, fling sampling, and elastic edge motion follow
`ui/touch.go` and `ui/draggable.go`. The pull-to-refresh threshold, held
position, and spoke indicator follow `ui/refresh.go`.
Precise scroll taking over from the wheel glide follows `ui/input.go` and
`ui/wheel.go`.
Scroll snapping geometry, positioning and settling follow `ui/snap.go` and
`ui/input.go` at the same revision.
The virtual outline and table follow `ui/outline.go` and `ui/table.go`
at the same revision. The Rust controls reuse
Plico declaration, input, painting and semantic projection. The same-window value
drag routing and grouped row payloads follow `ui/dragdrop.go` and `ui/list.go` at
that revision. The portable native drag source and drop target follow the gesture handoff,
offer matching and deferred materialization in `ui/dragdrop.go` and
`ui/data_drag.go` at the same revision.

The sidebar's container focus, prefix selection and section disclosure behavior
follow `ui/sidebar.go` at the same revision.
Navigation history focus recall follows `ui/router.go` at the same revision.

Pane sizing, limits and the overlay grip follow `ui/split.go` at the same revision.
The select trigger, chevron and listbox styling follow `ui/widgets.go`, and
the focus, option highlight and popup anchor sizing follow `ui/base.go`.
Search field and find bar behavior follow `ui/combobox.go` and `ui/feedback.go`
at the same revision.
Stepper geometry, repeat timing and numeric snapping follow `ui/indicators.go`
and `ui/widgets.go`. Number and decimal editing follow `ui/number.go` and
`ui/decimal.go`.
Form label columns, baseline alignment and caption activation follow `ui/form.go`
at the same revision.
Standalone accessibility relations follow `LabelledBy`, `DescribedBy`, and
`ErrorMessage` in `ui/form.go` and `ui/access.go` at that revision.
Inline editing and the distinction between rename and row submission follow
`ui/editable.go` and `ui/list.go`.

## Material implementation

`assets/materials/liquid_glass.wgsl` adapts the quartic/Snell lens, analytic
rounded-rectangle normal and tone curve from MyGO, Copyright (c) 2026 MyGo
contributors, MIT:

- Repository: https://github.com/egoist/mygo
- Revision: `ee3d4bd9bd741f197de231b9fd9b002e9db55577`
- Sources: `plugins/glass/glass.glsl`, `plugins/glass/glass.go`
- License: `mygo-LICENSE` in this directory.

The scene-sampling/coverage scaffold originated from Plico's Apache-2.0 shader
resource (`Plico.liquid_glass.wgsl`, SHA-256
`3a947918c0d32782a1bb065fdfb3f76c3dfe3cc9894921cf3712787ca194fe75`).
Framework-specific adaptation, parameterization, reflection and fallback code
are Apache-2.0. No GPL SDK or application business logic is included.

The interactive material also follows the hover/press timing and material-only
expansion in `Glass.BuildMaterial` / `pressed.PaintMaterial` in `glass.go`.
Retained uniform transitions, painting overflow, hit testing and scheduling are
Plico framework implementations.

Circular glass edges use the one-device-pixel linear coverage ramp and the
effect geometry fringe from MyGO's `internal/gpu/metal/shader.metal` at
revision `f651b1061d917336f31c3ede523cb49c524172eb` (MIT). The capsule's
distance and normal use the equivalent closest-point-on-a-segment form.

Elevation presets separate contact and ambient shadows, following the two-shadow
treatment of MyGO `examples/effort-slider/effort.go`. MyGO's glass material itself
casts no shadow. The preset values are Plico's design tokens, not an assertion of
pixel equality with native macOS materials.

Inset shadow semantics follow `internal/scene/scene.go`: clip to the caster and
paint the complement of a blurred hole. The shared command, Gaussian evaluation
and Skia replay are Plico implementations.

`src/preferences.rs` and `Theme::follow_preferences` adapt the display preference
contract and 45%/40% border/secondary-text contrast adjustments from MyGO
`ui/preferences.go` at the same revision, Copyright (c) 2026 MyGo contributors,
MIT. The host notification bridge and Plico integration are maintained here.

The optical lens preset in `assets/materials/liquid_glass.wgsl` adapts the magnification,
dispersive backdrop sampling and directional rim from `src/components/liquid-glass/engine.ts`
at [bilalgursen/liquid-glass ecc6812](https://github.com/bilalgursen/liquid-glass/tree/ecc6812b3344d494e1817280cc8529c4f4b302b4).
See [the MIT license](liquid-glass-LICENSE).

The native controls in `widgets/liquid.rs` follow the component families and
interaction patterns in [bilalgursen/liquid-glass at c2a6aad](https://github.com/bilalgursen/liquid-glass/tree/c2a6aade68fd655771cb98cce21100bbdbd258f3/src/components/liquid-glass).
The Rust controls and popup neck WGSL are native implementations.

The action-button droplet contour in `assets/materials/liquid_glass.wgsl`,
the paths in `assets/materials/action_icon.wgsl`, and the corresponding timing
in `src/widgets/liquid.rs` adapt `engine.ts`, `glass-layer.tsx`, and
`glass-action-button.tsx` from bilalgursen/liquid-glass revision
`48d2260c16c0354dcd786ff9c38d216ab0d47aec` (MIT, see `liquid-glass-LICENSE`).

The glass switch and checkbox adapt the dimensions, pointer thresholds,
spring parameters and check path from `controls/Switch.tsx` and
`controls/Checkbox.tsx` at the same revision.

The Select and Dropdown glass faces in `liquid_glass.wgsl` and portal
shadows in `materials.rs` adapt the Card tint, refraction curve, edge line
and shadow from `glass-popup.tsx` and `engine.ts` at the same revision.

The clear Play button face follows `glass-button-clear.tsx`,
`glass-button.tsx`, `glass-layer.tsx`, and `engine.ts` at the same
revision for its XL layout, refraction curve, rim lighting, and shadow.
Web-derived glass faces use the `engine.ts` signed-distance pixel footprint
(`fwidth`) and forward-sampled refraction direction. Custom glass also uses
the WebGL coverage mask, while the MyGO Regular and Clear presets use
MyGO's linear coverage.

The popup opening and replay curves, joined Select contour, and centered
menu and popover growth adapt `glass-popup.tsx` and `engine.ts` at that
revision. The gallery samples follow the matching `src/docs/demos`
examples.

The Tabs following spring and selection threshold, Badge marquee cadence,
and Slide to Confirm thumb geometry and spring parameters follow
`glass-lens.tsx`, `glass-badge.tsx`, and `glass-slide-to-confirm.tsx` at the
same revision.

The frosted Card face follows `glass-card.tsx` and the radial bend in
`engine.ts`. The RangeSlider's grab offset and pressed thumb geometry
follow `controls/RangeSlider.tsx` and `controls/glass/physics.ts`.

The Switch and Checkbox share the control-lens shading used by RangeSlider.
Their pressed bevels, refraction strengths and light/dark wells follow
`controls/Switch.tsx`, `controls/Checkbox.tsx`, and
`controls/glass/{physics,runtime,tokens}.ts` at the same revision.

Embedded platform view placement in `crates/plico-runtime/src/embedded_view.rs`
follows the content-box frame, viewport scaling, inert copies, and input covers
in MyGO's `ui/webview.go` at the same revision. It uses Plico's own retained layout
and presentation geometry.
The wgpu destination-erase command follows MyGO's `OpHole` in
`internal/scene/scene.go` and the coverage blend in `internal/gpu/gpu.go`
at the same revision.
The macOS WKWebView host follows the view stacking, clipping and coordinate
mapping in MyGO's `internal/darwin/webview.go` at the same revision.
The Windows WebView2 host follows the composition order, clipping and viewport
geometry in MyGO's `internal/windows/webview_embed.go` at the same revision.
The directional WebView2 keyboard focus handoff follows MyGO's
`ui/webview.go::webViewTabOut` and `internal/windows/webview_embed.go::TabInto`
at the same revision.
The macOS keyboard handoff follows MyGO's `internal/darwin/webview.go::TabInto`
and `internal/darwin/window.go::registerWindowClasses` at the same revision. It
uses focusable boundary views with Plico's existing AppKit window.
The X11 WebKitGTK host follows the layout clipping, z-order and viewport zoom
in MyGO's `internal/linux/webview.go` at the same revision. Its native child
uses X11 window shapes with the existing winit/wgpu shell.
The X11 directional keyboard handoff follows `TabInto` and the GTK focus
callback in MyGO's `internal/linux/webview.go` at the same revision.
