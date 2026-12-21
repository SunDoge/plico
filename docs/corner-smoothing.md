# Continuous corners

Rust layout/widget builders and backend-neutral renderer paint default to
`.corner_smoothing(1.)`. Values must be finite and in `0..=1`; an explicit zero
selects circular arcs. Native platform controls are not automatically restyled.

## Capsules and circles

Use `.capsule(32.)` on a Tree box or button for a 32 DIP high pill with
content-driven width. Set `.width(52.)` for a fixed track. Use `.circle(24.)`
for a circular thumb that cannot shrink inside a flex row. These helpers set
circular corners. Existing fully rounded rectangles also get the same edge
coverage automatically.

The wgpu renderer samples four strips inside pixels near curved caps. It
blends to the ordinary rounded-rectangle mask over the last physical pixel
of radius so animated corners don't switch abruptly. The built-in glass
material shares the cap calculation except for its web-specific masks.

Custom effects declared with `ShaderEffectSource::new` can reuse the same
mask in physical pixels. The output uses premultiplied color.

```wgsl
fn plico_effect(uv: vec2f) -> vec4f {
    let size = plico.resolution_time_scale.xy;
    let coverage = plico_capsule_coverage(uv * size, size);
    return vec4f(0.2, 0.4, 0.8, 1.) * coverage;
}
```

## Geometry

`plico_renderer::corner_shape::corner_shape` is the shared geometry constructor
for background fill, outline, uniform/side borders, content clipping and glass
panel clipping. A smoothed uniform border is an even-odd ring whose outer path
matches the background and whose inner path matches the inset content clip.

The previous single-cubic approximation has been replaced with MyGO's implicit
continuous-corner equation, adapted from `internal/raster/corner.go` and
`internal/gpu/metal/shader.metal` at MyGO revision `ee3d4bd9`. It uses the
`1.528665 * radius` transition extent, quartic correction and separate horizontal
and vertical clamp factors. The shape is the intersection of all four corners,
including unequal corners that can extend past a side's midpoint. Radii are
fitted by neighboring sums, as in MyGO.

One uses that reference field. Zero remains the circular primitive; intermediate
amounts interpolate the circular and continuous fields. MyGO applies one global
platform policy—continuous on macOS, circular on Windows/Linux—to fills, clips,
images, materials and shadows. Plico follows the same single-policy architecture,
but deliberately uses continuous corners across platforms for a stable framework
visual language. Fully rounded circles and capsules automatically clamp back to
exact circular arcs.

The shared contour is traced adaptively from the field, rather than substituting
an independently chosen Bezier shoulder. Local geometry is cached without its
translation (128 entries, no cached contour above 4096 elements). The adapted
formula's MIT license is retained at
`crates/plico-renderer/third_party/mygo-LICENSE`.

## Renderer cost and limits

Zero smoothing retains `RoundedRect` metadata. Enabled continuous corners are
shared adaptive contours, with segment deviation refined to 0.0125 logical
pixels (subject to the recursion bound). Wgpu currently uses its existing bounded cached path/clip rasterizer;
this is not a new analytical WGSL fast path. Animating radius/smoothing can
invalidate those rasters. Layout size does not change. Foreground blur and
corner easing add two inline floats to retained Paint; the measured 64-bit
record size is 416 bytes including alignment (previously 400). The size guard
was updated explicitly; these features do not add per-node callback objects.

Box shadows and inset shadows inherit the same continuous profile; the low-level
shadow convenience methods use it by default. Native/embedded widgets that paint
their own background must still adopt this geometry themselves; a containing
continuous clip does not rewrite their paint.

## Verification and preview

Golden numerical checks compare the Rust implicit field to ten values produced
by the unmodified local MyGO Go reference, including unequal radii and cramped
sides (tolerance 0.00002). Contour checks verify points on the field, translation
reuse and default behavior. The local adapter-required wgpu corner test compares
fill and clip alpha within two 8-bit levels. Existing circular quad checks remain
unchanged. Plico's path rasterizer and MyGO's fragment shader use different
antialiasing; these checks do not claim pixel-identical renderer output.

Rust Gallery provides **Component kit → Corners**, with a smoothing slider and
fill, border, and clipped artwork comparisons.
Typed Rust LiquidGlass now passes the same corner_smoothing field to its WGSL
contour. A GPU regression compares that implicit field against the shared
renderer geometry, including cramped corners, intermediate amounts and 2× DPI.
The opaque material fallback follows that contour too.

Run `cargo run -p gallery -- --scenario apps/gallery/scenarios/component-kit-corners.json --capture reports/corners.png`.
The lyric panel also explicitly enables it.

Generated screenshots are local artifacts, not committed documentation assets.
