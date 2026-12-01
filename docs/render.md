# Deterministic UI rendering

`plico-render` builds ordinary Plico views at injected frame times and renders
them without opening a window. It exports PNG and JPEG sequences
and pipes premultiplied RGBA frames to an FFmpeg sidecar for H.264 MP4 or VP9
WebM. It keeps one wgpu renderer, glyph cache and offscreen target warm for the
whole composition.

A composition declaring 29.97 FPS passes the same 30000/1001 rate to its
view, virtual clock and encoder. A zero FPS selects 30. Sequence indices
are local to their clips. Inactive sequence layers stay mounted so later
siblings keep their identity. Before a requested still or range, the source
builds earlier whole frames at their virtual times. GPU rendering, shutter
sampling and pixel readback begin with the requested output range. Numeric and sRGB color keyframes accept a
built-in easing or a closure, and color mixing resolves the current theme.

Run `cargo run -p plico-render --example timeline` to write `timeline.png`
from a 24 FPS composition. It uses a full-frame color layer and a timed text
layer. `still` and `frames` use the same wgpu capture path.

```rust,ignore
let mut composition = Composition::new(1920, 1080, 180, |ui, frame| {
    text(ui, "Hello")
        .font_size(64)
        .opacity(frame.interpolate(&[0., 20.], &[0., 1.]) as f32);
})
.fps(30.)
.scale(2.);

plico_render::video(&mut composition, "hello.mp4", VideoOptions::default())?;
```

FFmpeg is not downloaded by the framework. `VideoOptions::ffmpeg` selects a binary;
otherwise `ffmpeg` is resolved by the operating system. `ffmpeg-sidecar` is
built without its download feature.

`FrameOptions` sets the frame range and progress callback for `frames`, `images`, and `VideoOptions::frames`. Use `still` for an individual frame. Video encoders publish the completed file from a temporary sibling.

Use `images(&mut composition, "frames/%04d.png", FrameOptions::default())` for numbered files. A single decimal placeholder supplies the frame number, and `%%` emits a literal percent. Select `.transparent(true)` on the composition to keep unpainted areas clear in PNG. JPEG composites transparent pixels over black. `images_with_options` accepts an `ImageOptions` with a JPEG quality of 1–100 (default 90) and an encoder worker count. The UI keeps its single ordered timeline while the workers compress captured frames concurrently. Once an image is fully written, it replaces the destination.

`MotionBlur` samples deterministic subframes across a shutter interval and
averages premultiplied pixels. `Frame::sequence`, `shift`, `looped`,
`interpolate`, `spring` and `spring_in` use the same injected clock as normal
Plico animation channels.

This version performs one GPU-to-CPU readback per sample before writing raw
RGBA to FFmpeg. Platform encoders and direct IOSurface/D3D shared-texture/
DMA-BUF sinks are future optional backends; public wgpu APIs do not currently
provide a portable external-memory path.
