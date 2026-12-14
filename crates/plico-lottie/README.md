# plico-lottie

Load Lottie JSON with `Animation::load(bytes)`. Keep the animation across frames
and call `animation.paint(&mut scene, bounds, elapsed, repeat)` with time from
the host. Playback can seek in either direction. The composition is clipped
and centered within the destination, preserving its aspect ratio.

This crate supports 2D null, solid, shape and precomposition layers, parent
transforms, groups, static cubic paths, rectangles, ellipses, flat fills and
strokes. Numeric properties accept constant values, linear or cubic timing
and hold keys. The implementation bakes geometry into paths. Strokes under
nonuniform scaling and overlapping translucent groups can differ from After Effects.

Use vector-only assets. There is no text or bitmap renderer, expression
interpreter, mask compositor, path morphing, trim paths, gradient paint or
spatial interpolation. The loader reports unsupported layer and shape kinds.
It does not validate every optional field of the Lottie format. Inputs are
limited to 8 MiB, 16 levels of precomposition and 4,096 expanded layers, with
additional limits on expanded JSON values and shape work.

Design reference: MyGO `492277acc`, `plugins/lottie`. See
[the MIT notice](licenses/mygo-MIT.txt). No Go checkout is required.
