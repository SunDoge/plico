# Deterministic UI rendering

`plico-render` builds retained Plico views at injected frame times and renders
them without opening a window. It exports PNG and JPEG sequences
and uses FFmpeg to encode MP4, MOV and WebM files. It keeps one wgpu renderer, glyph cache and offscreen target warm for the
whole composition.

A composition takes an exact physical pixel size. For example, a 7 × 3 export at scale 2.5 lays out the view in a 2.8 × 1.2 DIP viewport. Percentage-sized content reaches the image edges.

A composition declaring 29.97 FPS passes the same 30000/1001 rate to its
view, virtual clock and encoder. A zero FPS selects 30. Sequence indices
are local to their clips. Inactive sequence layers stay mounted so later
siblings keep their identity. Before a requested still or range, the source
builds earlier whole frames at their virtual times. GPU rendering, shutter
sampling and pixel readback begin with the requested output range. Numeric and sRGB color keyframes accept a
built-in easing or a closure, and color mixing resolves the current theme.

Use `.background(Color::Accent)` for a themed backdrop or pass an explicit RGB color. `.transparent(true)` takes precedence. Set `.preferences(DisplayPreferences { .. })` to record a specific reduced-motion, transparency or contrast setting. Use `.localized(catalog.clone())` with an `Arc<plico_i18n::Catalog>` or an application localizer to record translated controls. Stills, video and the live composition preview use the same settings, including after a backward seek.

Run `cargo run -p plico-render --example composition_player` to play, pause, scrub and loop a composition in a desktop window. The preview plays its frames silently. Run `cargo run -p plico-render --example timeline` to write `timeline.png`
from a 24 FPS composition. It uses a full-frame color layer and a timed text
layer. `still` and `frames` use the same wgpu capture path.

```rust,ignore
let mut composition = Composition::new(1920, 1080, 180, |ui, frame| {
    plico_tree::widgets::text("Hello")
        .font_size(64.)
        .opacity(frame.interpolate(&[0., 20.], &[0., 1.]) as f32)
        .show(ui);
})
.fps(30.)
.scale(2.);

plico_render::video(&mut composition, "hello.mp4", VideoOptions::default())?;
```

The extension selects the default codec. MP4, M4V and MOV use H.264, and WebM uses VP9. Set `VideoOptions::codec` to `Codec::Hevc` for HEVC in MP4 or MOV, or use `Codec::ProRes` (422 HQ) or `Codec::ProRes4444` in MOV. Transparent compositions preserve alpha with VP9 and ProRes 4444. Other codecs composite over black. H.264, HEVC and VP9 require even image dimensions.

FFmpeg is not downloaded by the framework. `VideoOptions::ffmpeg` selects a binary;
otherwise `ffmpeg` is resolved by the operating system. `ffmpeg-sidecar` is
built without its download feature.

`FrameOptions` sets the frame range and progress callback for `frames`, `images`, and `VideoOptions::frames`. Use `still` for an individual frame. Video encoders publish the completed file from a temporary sibling.

To stop an export, keep a clone of `FrameOptions::cancellation` and call `cancel()` from a host thread or the progress callback. The renderer checks for cancellation between preroll frames and shutter samples. Cancellation returns `Error::Cancelled`. An in-flight codec operation can finish before control returns. A cancelled video keeps the previous destination file, and image sequences retain individual images already written.

Use `images(&mut composition, "frames/%04d.png", FrameOptions::default())` for numbered files. A single decimal placeholder supplies the frame number, and `%%` emits a literal percent. Select `.transparent(true)` on the composition to keep unpainted areas clear in PNG. JPEG composites transparent pixels over black. `images_with_options` accepts an `ImageOptions` with a JPEG quality of 1–100 (default 90) and an encoder worker count. The UI keeps its single ordered timeline while the workers compress captured frames concurrently. Once an image is fully written, it replaces the destination.

`MotionBlur` samples deterministic subframes across a shutter interval and
averages premultiplied pixels. `Frame::sequence`, `shift`, `looped`,
`interpolate`, `spring` and `spring_in` use the same injected clock as normal
Plico animation channels.

The wgpu capture path performs one GPU-to-CPU readback per shutter sample. Both FFmpeg and the Linux GStreamer backend consume CPU-side pixels. Direct IOSurface, D3D shared-texture and DMA-BUF export remain open work.

### Audio in video exports

Decode a WAV with `Sound::open(path)` or `Sound::decode(bytes)`, or use `Sound::new(rate, channels, samples)` for generated audio. Enable `plico-render/audio-codecs` to also decode MP3, Vorbis, FLAC and AAC. Keep a shared sound outside the view so successive declarations identify the same voice.

```rust,ignore
let cue = std::sync::Arc::new(plico_render::Sound::open("cue.wav")?);
let mut composition = Composition::new(640, 360, 90, |ui, frame| {
    frame.sequence(ui, 30, 45, |_, local| {
        local.audio(&cue, plico_render::AudioOptions::default());
    });
});
```

This cue begins at frame 30, plays from its beginning, and stops when the sequence ends. `AudioOptions::start` trims the clip. Set `looping` to repeat from the trim point, and vary `volume` per frame for a smooth gain ramp. Zero volume selects unity gain, following MyGO. Omit the audio declaration for silent frames. The mixer uses the encoded frame rate and resamples each sound to stereo at 48 kHz. MP4 carries AAC, WebM carries Opus, and `VideoOptions::audio_bitrate` defaults to 192 kbps. A composition with no declared audio exports a video-only stream.

### Linux system video encoder

Build `plico-render` with the `linux-gstreamer` feature and set `VideoOptions::encoder` to `Encoder::System` to use installed GStreamer plugins. The backend tests candidate encoders at the output resolution. H.264 and HEVC try VA-API and NVIDIA before software encoders. VP9 tries VA-API and then libvpx. MP4 and MOV use AAC for declared audio, and WebM uses Opus. Audio and video use the same rational timeline as the FFmpeg backend.

Linux builds of this feature require the GStreamer core and app development libraries. A typical Debian/Ubuntu installation uses `libgstreamer1.0-dev`, `libgstreamer-plugins-base1.0-dev`, and the good, bad, ugly and libav plugin packages. `Error::UnsupportedEncoder` reports a missing encoder, parser or muxer. Use `Encoder::Ffmpeg` (the default) for ProRes and transparent VP9. `mise run test:rust -- -p plico-render --features linux-gstreamer --test linux_encoder -- --include-ignored` exercises real codecs and reads back the resulting streams with FFmpeg.

### Windows system encoder

On Windows, `Encoder::System` writes H.264 or HEVC to MP4/M4V using Media Foundation. It loads the Windows media libraries on demand and enables installed hardware transforms. Codec availability depends on the Windows edition and installed extensions. Choose `Encoder::Ffmpeg` for other containers and codecs. Input frames are black-composited, limited-range BT.709 NV12. A composition with sound produces a stereo 48 kHz AAC track. The system encoder remuxes the compressed video alongside the soundtrack before publishing the destination. `mise run test:windows` exercises native H.264/AAC encoding and decodes the video colors and audio samples.


### macOS system encoder

On macOS, `Encoder::System` uses AVAssetWriter for H.264 and HEVC in MP4/M4V
or MOV, and Apple ProRes 422 HQ and 4444 in MOV. Transparent ProRes 4444
requires macOS 12 or later for the premultiplied alpha attachment. The writer
uses readback pixels in a BGRA Core Video buffer. It preserves the rational
composition rate, including NTSC rates. Held images span the intervening
frames, with a final sample at the last frame time. Set
`VideoOptions::constant_rate` to encode every frame.

A composition declaring audio adds a stereo 48 kHz AAC track. AVFoundation
remuxes it with the encoded video before atomic publication. The full
`macos-native` workflow runs the following command and checks the exported
files with ffprobe and FFmpeg.

```sh
mise run test:rust -- -p plico-render --test macos_encoder -- --ignored
```
