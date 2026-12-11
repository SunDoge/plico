# Video playback

`plico-video` supports native GStreamer playback, predecoded bitmap frames,
native frame-decoder workers, and browser media decoding.

## Desktop GStreamer

Enable `plico-video/gstreamer` on Linux, macOS or Windows. Install the GStreamer
runtime, its development files, and the plugins required by your media. On
Debian or Ubuntu, install `libgstreamer1.0-dev`,
`libgstreamer-plugins-base1.0-dev`, `gstreamer1.0-plugins-base`, `gstreamer1.0-plugins-good`,
`gstreamer1.0-plugins-bad`, and `gstreamer1.0-libav`. The target SDK must match
the Rust target architecture and ABI. See the official
[macOS installation](https://gstreamer.freedesktop.org/documentation/installing/on-mac-osx.html)
and [Windows installation](https://gstreamer.freedesktop.org/documentation/installing/on-windows.html)
instructions for toolkit and runtime discovery. Linux playback is tested.
macOS and Windows native playback and app bundling still require verification.

```sh
cargo run --locked -p plico-video --features gstreamer-player --example gstreamer_player -- /path/to/video.mp4
cargo run --locked -p gallery --features gstreamer -- --component video
cargo run --locked -p framebank --features video
cargo run --locked -p stillroom --features video
```

The standalone player accepts a path or a media URI and uses an embedded clip
when started without an argument. It enables the NV12 wgpu surface on
supported sources. Gallery uses the bitmap view with a silent audio sink.
Framebank and Stillroom share an embedded player with pause, seek and mute.
The browser uses its HTML media element.

Store one `GstreamerPlayer` in application or component state. Use
`open_path`, `open_url`, `open_bytes` or `open_owned_bytes`, and pass a callback
that requests a declaration through the handle provided by `ui.local_async`.
Read the latest bitmap from `player.snapshot().frame` and display it with
`bitmap(frame).show(ui)`.
The player exposes pause, play, time-based seek, looping, mute, and a snapshot
with duration, seek support, playback state, errors and the latest decoded
bitmap with its stream timestamp. Media without a playable video track reports
an error. When GStreamer identifies a missing video decoder, the error names
the format. The Gallery and standalone player show
the progress slider when GStreamer reports seek support and a known duration.
The slider uses `retain_value_while_pressed()` so incoming playhead updates
do not move the thumb while a pointer is holding it. The binding still reports
new pointer values for live scrubbing.
Reading a snapshot shares the immutable pixels. Embedded inputs serve byte
ranges from memory through a seekable `appsrc`. `open_owned_bytes` accepts an
owned buffer or a static slice and shares that storage with the decoder.
`open_bytes` copies the borrowed slice into a buffer with the required lifetime.
`close()` waits for cleanup. Drop requests
cleanup on the worker, so a closed window can return without waiting for a
network source to shut down.

MyGO stages embedded clips in an anonymous seekable file on Linux. Plico
passes the existing memory to a seekable source. In a Linux Release ABBA run
on one CPU core, the call returning a player for a 64 MiB input went from
17.71–17.86 ms with a private temporary file on Btrfs to 4.50–4.82 µs with a
shared buffer. The 32 KiB case went from 23.22–28.66 µs to 7.42–7.51 µs.
The probe times input preparation and worker launch. Time to first picture,
demuxing, and decoding are separate. Playback tests seek in both WebM and
an MP4 with its index at the end and verify that closing releases the encoded
buffer.

The system pipeline owns the audio/video clock. A clock-synchronized
`appsink` hands off one queued frame, and the worker publishes the latest
picture. HTTP playback uses progressive download buffering to support seekable
containers. The original architecture reference was MyGO `e577a4d7`
(`ui/video/gst_linux.go`).

Following MyGO's duplicate-picture check, the worker compares the preroll
with the first playing sample. If the buffer, caps and segment match, the
published frame keeps its identity and skips a second pixel copy and upload.
A successful seek clears the comparison. The WebM playback regression
observes frames at publication, checks that starting playback reuses the
initial bitmap, and verifies that seeking back to the same timestamp publishes
a fresh picture.

For native playback, enable `gstreamer-wgpu` (GStreamer 1.18 or newer), set
`GstreamerOptions::prefer_nv12`, and host `player.surface()` in a
`SurfaceSource` layout slot. The mailbox exposes `snapshot.nv12_frame` for
eligible software-decoded NV12 or I420 sources. The worker interleaves I420
chroma and carries matrix, code range and chroma siting. Tightly packed
decoder planes can be read directly during texture upload. Padded rows are
packed into reusable CPU buffers. The surface reuses its GPU textures across
frames.
Sources with alpha or unsupported formats use `snapshot.frame` and the
ordinary RGBA texture path. HDR transfer and native decoder texture sharing
remain separate work.

Use `player.surface().with_progress_interval(Duration::from_millis(100))` when
the host view only needs periodic progress updates during playback. The
standalone player uses this cadence. The interval applies to forward media-time
updates while playing. Paused seeks, backwards jumps, playback state,
duration, seekability and errors can refresh the controls immediately.
Frame painting and exact snapshot reads remain independent. Zero is the
default and refreshes the view on every position change.

```sh
cargo test --locked -p plico-video --features gstreamer --test gstreamer_playback -- --ignored
```

The playback suite uses a real VP9/Opus clip and covers paused preroll, rapid
seeks, replay, looping, file path escaping, missing media, audio-only input, and paused seeking
through an HTTP server with byte-range support. It also generates an H.264/AAC
MP4 with FFmpeg (with libx264) and verifies that GStreamer opens it, reports
seek support, produces the expected picture after seeking, and plays to the end.

Following MyGO's retired-frame reuse, the player keeps up to two retired RGBA
allocations available for recycling while playing and releases them on pause.
A frame still referenced by a snapshot
or renderer resource keeps its original pixels. Once reclaimed, the
allocation is used for a new bitmap with a new renderer resource identity.
The worker also retains the last parsed video caps.

In a Release A/B on an Intel Core Ultra 9 285K, each run mapped and copied 240
already decoded samples per size after 20 warmup frames. Two runs per version
were alternated on one CPU core. At 1080p, handoff p95 fell from 680–730 µs to
659 µs. At 4K, p95 fell from 1.90–1.91 ms to 1.83–1.85 ms, while p50 was
1.61–1.62 ms before and 1.62–1.64 ms after. Timing starts with a decoded
GStreamer sample and ends with an immutable Plico bitmap.

The timing probe is available at Git revision `7d578f9c`.

```sh
cargo test --locked --release -p plico-video --features gstreamer --lib profile_rgba_frame_handoff -- --ignored --nocapture
```

Plico's RGBA bitmap path classifies opacity before handing a new image to
the renderer. It caches the result per immutable bitmap. Any nonopaque pixel
still selects straight-alpha upload and premultiplication. This keeps RGBA
transparency while reducing the
per-frame classification work that a format such as MyGO's NV12 avoids.

The initial scan checked sixteen alpha bytes at a time. On the same CPU,
an ABBA Release run classified 160 fresh opaque bitmaps per
size per run after 20 warmups. It reused the same CPU allocation and timed the
initial opacity query on each new bitmap. At 1080p, p50 dropped from 376 µs to
158–161 µs. At 4K it dropped from 5.57–5.60 ms to 1.54–1.58 ms. These results
cover opacity classification. The wgpu regression compares straight-alpha
bitmap output with already premultiplied RGBA pixels.

A follow-up groups the reduction into 1 KiB blocks so the compiler can
vectorize the scan, with early termination after the first nonopaque block.
In four Release runs per version on the same CPU, 4K p50 went from
1.53–1.57 ms to 0.86–0.88 ms and 1080p p50 from 161–162 µs to 153 µs.

The timing probe is available at Git revision `7d578f9c`.

```sh
cargo test --locked --release -p plico --lib profile_uncached_bitmap_opacity -- --ignored --nocapture
```

The Gallery's `video_profile` example exercises live GStreamer playback
through a renderer widget in the retained tree and wgpu submission. Pass
`--nv12` to compare the two-plane path with the default RGBA profile. The
benchmark waits for each submission to complete against a 1:1 offscreen
target and prints the media timestamps sampled. `media poll` measures the
surface consuming the latest decoded frame and includes NV12 texture uploads.
`--progress-update-ms` limits how often playback status requests a UI
rebuild. Decoder work runs concurrently and is outside the reported CPU times.

```sh
ffmpeg -f lavfi -i testsrc2=size=3840x2160:rate=60 -t 5 \
  -c:v libx264 -threads 6 -preset ultrafast -crf 26 -pix_fmt yuv420p -movflags +faststart /tmp/plico-4k60.mp4
cargo run --locked --release -p gallery --features gstreamer-wgpu \
  --example video_profile -- /tmp/plico-4k60.mp4 --warmup 24 --frames 90
```

The earlier 4K60 RGBA comparison used the immediate bitmap declaration with
the same source snapshot in separate build
directories and restored only the per-pixel opacity scan in the baseline. For each Vulkan adapter,
the Release binaries ran in ABBA order with the same CPU affinity. Values
below are the ranges of the two runs, in milliseconds.

| Adapter | Node sync p50 | CPU to submit p50 | CPU to GPU completion p50 | CPU to GPU completion p95 |
| --- | ---: | ---: | ---: | ---: |
| RTX 5080 | 2.69–2.85 → 2.09–2.14 | 5.39–5.72 → 4.68–4.80 | 6.18–6.51 → 5.40–5.51 | 9.42–9.55 → 6.01–6.36 |
| Intel ARL | 3.16–3.32 → 1.63–1.74 | 6.76–6.82 → 4.06–4.25 | 20.26–20.98 → 17.48–18.57 | 25.08–26.62 → 20.92–23.92 |

The serial Intel run spans more media time than the 89 intervals between
90 consecutive 60 Hz frames. Its latest-frame mailbox can skip pictures
under this load. These runs measure offscreen completion, with system
composition and physical presentation outside the timing.

With `PLICO_GPU_TIMER=layers`, an additional run on the optimized version
returned 90 timestamps per adapter. Median time within the frame encoder's
GPU markers was 0.18 ms on the RTX 5080 and 8.74 ms on Intel ARL. The markers
cover the encoded frame and final blit. Queue uploads and separately encoded
mipmap work are outside that bracket.

MyGO `e577a4d7` keeps compatible video textures across frame updates.
Plico's wgpu image cache can now reuse the texture and sampler binding of
the entry already selected for eviction, even while a CPU snapshot remains
live. Reuse requires the same texture layout and a single compatible
binding that the cache owns. Draw streams referencing the old pixels
and textures with pending mip work are excluded. Replaying an evicted
snapshot uploads its original bytes under its original identity.

On Intel ARL, a new 4K60 ABBA run of the profile above created 19–22 bindings
before the change and 11–18 after, with 114 uploads in each run including
warmup. CPU-to-GPU-completion p50 went from 18.77–19.37 ms to
17.15–18.55 ms. This comparison kept the existing blit shader. A separate
same-size fragment-coordinate blit experiment produced overlapping timings,
so the shader experiment was discarded.

MyGO's Metal video path samples single-level textures. Plico also uses
only the base level on its GPU mip-generation path for pixel-aligned 1:1
draws with unmodified UV coordinates. If the same bitmap is later drawn
smaller, the cache generates its mipmaps from the existing texture. The GPU
regression checks pixel equality and upload count across the transition.

In a 4K60 Release comparison with mip generation as the only changed
behavior, CPU-to-GPU-completion times on Intel ARL improved from
16.55–16.60 ms to 14.66–16.28 ms at p50 and from 17.34–18.76 ms to
15.92–17.13 ms at p95. RTX 5080 p50 moved from 5.39–5.41 ms to
5.27–5.33 ms. Each reported range covers two offscreen Vulkan runs.

A separate 4K60 Release ABBA comparison changed only the opacity reduction
block size. Node sync p50 went from 2.06–2.09 ms to 1.73–1.88 ms on Intel ARL
and from 2.15–2.31 ms to 1.82–2.11 ms on the RTX 5080. Offscreen GPU
completion p50 moved from 16.61–16.62 ms to 16.44–16.52 ms on Intel ARL.
On the RTX 5080, the before and after ranges overlapped at 5.08–5.35 ms
and 4.86–5.28 ms, respectively.

### NV12 scene rendering

MyGO draws NV12 directly from a luma texture and an interleaved chroma
texture. The wgpu renderer accepts `ExternalNv12Texture` through the same
`Scene::draw_external_surface` path as an external RGBA texture. It samples
`R8Unorm` and `Rg8Unorm` and converts to RGB in the same draw, including
ordinary clip and layer coverage. A 5×3 readback agrees with a CPU reference within two
8-bit levels per channel for BT.601, BT.709 and BT.2020 matrix coefficients,
each in full and limited range. The tests cover centered, left-cosited and
top-left chroma, including partial blocks in odd-sized frames. An isolated
rounded layer with translucent video matches the RGBA scene and repaints
when the producer updates the frame revision.

At 3840×2160 the uploads are 33,177,600 bytes for RGBA and 12,441,600 bytes
for NV12, a reduction of 62.5%. The Release experiment alternated the two
paths in ABBA order, twice per adapter, with 24 warmup and 120 measured
frames per run. Both paths upload precomputed CPU pixels to reusable textures,
record an external surface and render the scene to a same-size RGBA target.
Values are p50 ranges in milliseconds.

| Vulkan adapter | CPU to submit, RGBA → NV12 | CPU to GPU completion, RGBA → NV12 |
| --- | ---: | ---: |
| Intel ARL | 1.84–2.35 → 0.53–0.56 | 7.37–10.30 → 4.65–4.80 |
| RTX 5080 | 1.45–1.51 → ≈0.46 | 1.90–1.97 → ≈0.71 |

The benchmark covers upload and offscreen scene rendering. The native
GStreamer integration additionally tests WebM frame pixels and seeking
through the scene, and uses an actual QuickTime Animation video to verify
alpha in the RGBA fallback.

```sh
cargo test --locked --release -p plico-wgpu --test renderer_gpu video_planes:: -- --ignored --nocapture
cargo test --locked -p plico-video --features gstreamer-wgpu --test gstreamer_playback gstreamer_gpu -- --ignored
```

The live 4K60 H.264 profile compared RGBA and NV12 with the same native
widget, original clip and target size. Each Vulkan adapter ran Release
ABBA, with 24 warmup and 90 measured frame deliveries per run. Values
are milliseconds, measured after a picture is available from the worker.

| Vulkan adapter | CPU to submit p50, RGBA → NV12 | CPU to GPU completion p50, RGBA → NV12 |
| --- | ---: | ---: |
| Intel ARL | 4.64–4.97 → 1.84–1.96 | 16.31–16.62 → 10.96–11.17 |
| RTX 5080 | 4.38–4.60 → 1.24–1.25 | 5.03–5.21 → 1.65–1.68 |

The measured NV12 runs covered 90 consecutive 60 Hz pictures per adapter.
The decoder ran concurrently. The test excludes display presentation.

Following MyGO's YUV bitmap path, Plico can keep a read-only mapping of the
decoder's tightly packed luma plane. NV12 also shares packed chroma. I420
still interleaves Cb and Cr into a reusable buffer. Up to three decoder
buffers can stay mapped across frames. If a reader holds those snapshots,
subsequent pictures use owned planes until a mapping is released. This keeps
snapshot contents stable and bounds the number of decoder buffers retained
by the player. The wgpu upload is unchanged.

A Release ABBA test alternated two already decoded 4K samples, with 20
warmup and 240 timed handoffs per run on one CPU core. I420 p50 went from
1.057–1.059 ms to 166.6–167.3 µs and p95 from 1.20–1.27 ms to 182–196 µs.
Packed NV12 p50 went from 964–985 µs to 0.464–0.467 µs. The test times
mapping, optional plane packing, and publication of the read-only picture.
Decoder execution, GPU upload and display presentation are separate.
The live 4K60 profile also submitted 90 consecutive frames on both RTX 5080
and Intel ARL with this handoff.

The timing probe is available at Git revision `7d578f9c`.

```sh
cargo test --locked --release -p plico-video --features gstreamer-wgpu --lib profile_native_frame_handoff -- --ignored --nocapture --test-threads=1
```

### Video frames and host-view updates

The native `SurfaceSource` render path can reuse declarations on a paint-only
widget update. The explicit snapshot path still evaluates the view. In a
4K60 NV12 Release ABBA comparison using the same retained render path, adding
`--progress-update-ms 100` reduced host declaration passes from 90 to 15 on
both RTX 5080 and Intel ARL. Each run painted and submitted all 90 consecutive
decoded pictures after 24 warmup frames. Median host frame construction went
from 45 µs to 17 µs on RTX 5080 and from 41 µs to 15 µs on Intel ARL. The
host view in this profile contains one video slot. These offscreen timings
cover host frame construction and do not measure display refresh rate.

The same paint path keeps one owned placement snapshot for the current host
paint revision. It inserts the current widget fragment for encoding and
restores the slot afterwards so the snapshot does not retain the video frame.
A Release ABBA comparison at 1.25× scale used a native picture slot next to
static clipped rows and alternated the picture on every frame. With 2,048
rows, the host cloned 4,099 placements per paint before reuse and zero
after warmup. CPU time from preparing the host frame through scene encoding
fell from 450–452 µs to 147–148 µs at p50. With 128 rows, p50 went from
33.8–33.9 µs to 16.7 µs. Cached and uncached encoders produced identical
flattened commands for both pictures. GPU execution and display presentation
are outside this measurement.

The same benchmark now compares scene-fragment reuse after the host placement
snapshot is warm. The host re-encodes the native slot and its ancestors and
reuses the surrounding scene fragments. With 2,048 rows, frame construction
through scene encoding fell from 144–145 µs to 74–75 µs at p50. With 128 rows
it fell from 16.4–16.5 µs to 4.7–4.9 µs. Both paths produced identical
flattened commands. Separate Vulkan readbacks verified identical pixels
at 1.5× scale with rounded clipping, group opacity and partially transparent
images. Small scenes use the full encoder. Measurements use stable
surrounding content.

The retained encoder groups up to 32 consecutive static siblings on either
side of the hosted slot or its ancestors. These groups preserve paint order
and end before controls whose shared outline is drawn by the parent. A
Release ABBA comparison on the same CPU core used the profile below with
the cache already warm. In the 2,048-row frame, the number of reused scene
fragments fell from 2,048 to 64, and CPU frame-construction plus encoding p50 went from
72.4–75.8 µs to 9.8–10.0 µs. For 128 rows, p50 went from 4.67–4.87 µs to
1.44–1.49 µs. The three Vulkan readback runs placed the changing picture
between static siblings and matched full rendering pixel for pixel.

With a single movable scrollport, the host emits the scrollport and its
ancestor clips in the main command stream. Static siblings can still use
retained fragments. The warm benchmark with 2,048 surrounding rows and a
stationary scrollport measured 144.8–145.2 µs at p50 with placement reuse
and 10.9–11.0 µs with scene-fragment reuse. Runtime tests cover a hosted
slot inside and outside the scrollport, before and after a scroll.
The wgpu scroll-copy regression also alternates grouped and ungrouped
static fills across frames, asserts an actual pixel-copy plan, and compares
the result with full replay. Changes to the fills themselves still invalidate
the copy.

With several movable scrollports, the host keeps each port and its ancestor
clips inline while retaining static siblings. The last eligible hint follows
the full encoder's paint order, and the hint still describes a single port.
In the same Release comparison with two stationary scrollports and 2,048
surrounding rows, frame construction through scene encoding p50 went from
147.27–147.30 µs with placement reuse to 12.78–12.80 µs with scene-fragment
reuse. Runtime tests scroll sibling and nested ports separately and compare
the hint and command stream with full encoding. A Vulkan pixel test covers
two side-by-side scrollports in a clipped, translucent host.

The host can also carry these cached fragments across a verified local scroll
projection. It refreshes the moved placement ranges from the latest backend
commit and can update paint in disjoint branches in the same frame. Layout,
topology, transform, and inherited clip changes use a fresh snapshot.

In a Release ABBA comparison, two scrollports moved by four logical pixels
on every sample while a hosted picture also changed. With 2,048 surrounding
rows, placements cloned per frame fell from 4,165 to 66 and host frame
construction through scene encoding p50 fell from 459–463 µs to
26.3–26.7 µs. Each run measured 160 frames after 20 warmup frames at 1.5×
scale. Wheel dispatch, GPU execution and display presentation are outside the
timing. The tests compare consecutive moving frames with full replay and
verify the fallback when a sibling is inserted.

```sh
cargo test --locked --release -p plico-runtime --lib profile_hosted_scene_while_scrolling -- --ignored --nocapture --test-threads=1
```

When a host update changes paint while placement stays stable, the encoder
maps each changed placement to its cached sibling group and invalidates the
groups and their ancestors. A 2,048-row Release ABBA profile alternated the
highlight between two rows in different groups and changed the hosted picture
on each frame. Two placements were cloned per measured frame, down from
4,099. CPU scene encoding p50 fell from 135.6–137.3 µs to 19.1–19.3 µs.
The CPU frame p50 including view declaration and synchronization went from
1.52–1.54 ms to 1.08 ms. Layout and transform changes still rebuild the
placement snapshot. GPU readbacks verify the highlight colors and the
following scroll update against full replay.

The two-scrollport benchmark also alternates the highlight in a separate
branch while both ports move. Both paths use the same local backend scroll
projection. Adding hosted scene reuse reduces the placement clones from
4,165 to 68 per frame. CPU frame time through scene encoding, including view
declaration and synchronization, goes from 1.56–1.58 ms to 1.11 ms at p50
and from 1.69–1.70 ms to 1.21 ms at p95. The regression also changes the
moving scrollport's own background to verify the full-encoding fallback.

```sh
cargo test --locked --release -p plico-runtime --lib profile_hosted_scene_with_paint_updates -- --ignored --nocapture --test-threads=1
```

```sh
cargo test --locked --release -p plico-runtime --lib profile_hosted_placement_snapshot -- --ignored --nocapture --test-threads=1
```

## Browser media

On `wasm32-unknown-unknown`, initialize `BrowserVideoPlayer::from_bytes(bytes,
mime, wake)` in `ui.local_async`. Call `play()` to start, update visibility and
motion preferences with `set_presentation`, and use `take_frame` to retrieve
new RGBA pictures. Retain the last picture while paused or awaiting a new
frame. The browser plays audio directly. Use `from_url(url, wake)` for
streamed media. Its origin must permit anonymous CORS access for pixels to be
readable. Caller-supplied blob URLs remain valid after close.

If browser autoplay policy denies sound, the backend retries muted. Muted
media pauses while its picture is hidden, the window is hidden, or motion
is reduced. Audible media can continue while its picture is hidden. Dropping
the player or calling `close()` stops playback, detaches listeners and revokes
a player-owned blob URL.

The Gallery's Video component plays an embedded WebM on Web. Its desktop
preview uses clocked bitmap frames in builds without GStreamer.
Open the Web Gallery with `?component=video`.
Run `bun run test:browser-gallery` to build the component previews, serve them
on a temporary loopback port and verify the canvas controls and pixels in Chrome.

The browser probe verifies VP9 color frames, Opus audio samples, seek, rate,
loop, replay, fallback scheduling, reduced motion and cleanup in Chromium. It
uses a local 64×48 red/green/blue clip with a 440 Hz tone. With Bun, mise, the
Rust `wasm32-unknown-unknown` target and Google Chrome installed, run:

```sh
bun install --frozen-lockfile
bun run test:browser-video
```

The test selects the wasm-bindgen CLI matching Cargo.lock. Set `CHROMIUM_PATH`
to use a different Chromium installation, or install Playwright's Chromium.
The same built module runs under Playwright Firefox and WebKit:

```sh
node crates/plico-video/web/smoke.cjs target/browser-video-probe firefox
node crates/plico-video/web/smoke.cjs target/browser-video-probe webkit
```

On Linux the WebKit probe uses GStreamer’s software VP9 decoder for reproducible
paused seeks. It checks the 440 Hz playback tone on its own temporary PulseAudio
sink, using `pactl` and `parec`. A PulseAudio-compatible PipeWire server also
works. The probe removes the sink on exit.

## Experimental libmpv backend

Enable `mpv` to build this backend with a compatible libmpv runtime and
development files. The experiment was tested on Linux.

`Player::from_bytes(bytes, options)` opens an in-memory file through a seekable
libmpv stream. Use `load_bytes(bytes)` to replace it in the same player.
`GpuPlayer::load_bytes` uses the same input path. Passing an `Arc<[u8]>`
shares the encoded bytes and keeps them alive until mpv releases the stream.

### Run the libmpv player

```sh
cargo run -p plico-video --features desktop-player --example player -- /path/to/video.mp4
```

The example takes one file path or URL. It offers play/pause and ±10-second
seeking. It renders at a fixed 1280×720 output resolution and aspect-fits the
result inside a resizable, rounded/clipped layout slot. Source aspect-ratio
letterboxing is handled by mpv. This is not a finished media-player application.

### libmpv architecture

The host owns `Player`; UI state never serializes mpv handles or pixel storage.
A control worker owns commands, event draining and property snapshots. A separate
render worker owns the software render context. The libmpv update callback only
posts a coalesced notification into a bounded channel; it does not call mpv or
paint UI. Rendering sleeps until a notification, rather than polling at video
refresh rate. Service snapshots are sampled at up to 10 Hz (including while
paused); the demo refreshes its time label on snapshot changes.

The renderer publishes one latest immutable RGBA frame, replacing the previous
one. `VideoSurface` implements the framework renderer-widget contract and draws
that frame directly through the backend-neutral image brush API. There is no
PNG encoding, hex encoding or frame pixel data in the declaration tree. New
image identity invalidates the scene, including with damage tracking and
present skipping. The latest-frame mailbox is bounded; renderer/cache resources
can additionally retain older frames while those are in flight.

mpv's `rgb0` output has an unspecified fourth byte: the adapter explicitly sets
alpha to 255. Output storage is backed by `u32` for the required minimum
alignment. This reference path allocates an output buffer and an RGBA buffer
per frame, copies/converts on CPU, and then uploads through the renderer. It is
**not** zero-copy and hardware decoding is explicitly disabled.

Dropping `Player` requests shutdown and joins its workers; the render context
is freed before its associated mpv client. Shutdown latency with stalled network
sources has not been validated. Errors are available in `Snapshot::error`.

### libmpv validation and limits

A locally generated 1280×720/30 fps MPEG-4 test pattern was decoded and displayed
in a Skia Vulkan window under Xvfb. A screenshot was inspected for image output,
aspect fitting and rounded clipping, with `PLICO_SKIA_DAMAGE=1` and
`PLICO_SKIA_PRESENT_SKIP=1`. This is a software-driver functional test, not a
hardware GPU performance measurement or a cross-platform certification.

```sh
ffmpeg -f lavfi -i testsrc2=size=1280x720:rate=30 -t 6 -c:v mpeg4 /tmp/plico-video.mp4
cargo run -p plico-video --features mpv --example probe -- /tmp/plico-video.mp4
cargo test -p plico-video --features mpv --lib
```

The probe asserts frame production, advancing playback position, stable paused
position, exact seek, resuming, and changed image commands. Unit tests check
invalid dimensions and stable versus replaced frame scene identity. The probe's
`mean_render_wall_us` includes libmpv's frame-timing wait; it must **not** be
reported as decode CPU time or GPU upload time. Native media/window tests are
manual; no libmpv installation or GUI test was added to CI.

Still to validate: real audio output/synchronization, subtitles, 1080p/4K CPU
and GPU costs, native platform packaging, network errors/cancellation, HDR,
direct hardware-decode texture sharing and integration with Plico's normal
scene compositor. Software output does not prove that mpv's GPU output can be
integrated with Plico's Vulkan renderer.
Any distributed libmpv binary and its dependencies need their own license and
source-distribution compliance; this experiment does not bundle native binaries.

## wgpu OpenGL GPU-render probe

The opt-in `mpv-wgpu-gl` path integrates libmpv's OpenGL render API with the
normal Plico scene compositor on Linux EGL. libmpv performs decode, color
conversion and scaling directly into a GL texture imported by wgpu. The
staging implementation remains available through `PlayerOptions::prefer_zero_copy`
for A/B comparisons and compatibility.

```sh
ffmpeg -f lavfi -i testsrc2=size=1280x720:rate=30 -t 4 \
  -c:v libx264 -pix_fmt yuv420p /tmp/plico-video-h264.mp4
WGPU_BACKEND=gl cargo run -p plico-video --features mpv-wgpu-gl \
  --example gpu_probe -- /tmp/plico-video-h264.mp4
```

On 2026-11-12 the end-to-end probe rendered and composed non-black 640×360
frames on `Mesa Intel(R) Graphics (ARL)`. Hardware decode is requested with
`hwdec=auto`; actual selection depends on the available X11, Wayland or DRM
native display and must be read from libmpv diagnostics.

This does not make the default Vulkan/Metal renderer interoperable. libmpv's
stable public render API has OpenGL (and newer builds have D3D11), but no
caller-owned Vulkan or Metal target. Product integration therefore needs a
generic external-GPU-surface lifecycle in Plico, a GLES renderer option for the
first backend, and software fallback. A high-level wgpu-created texture was
readable by copy commands but sampled stale after foreign GL writes on this
Mesa/wgpu GL combination. Explicitly importing an initialized native texture
with its correct HAL resource state resolves that failure. Vulkan DMA-BUF,
Windows D3D sharing and macOS IOSurface remain separate follow-up backends.

### HAL-imported GL texture experiment

The default GPU path replaces the staging bridge with a native GL texture
imported through `wgpu-hal`. Set `PlayerOptions::prefer_zero_copy` to `false`
to use the staging reference path for A/B comparison. The texture is allocated
and initialized in the wgpu EGL context, wrapped with
`Device::create_texture_from_hal(..., TextureUses::RESOURCE)`, rendered into by
libmpv, and sampled directly by Plico. This path allocates no CPU frame buffer
and performs neither `glReadPixels` nor a per-frame `Queue::write_texture`.
Both sides issue commands through wgpu-hal's single locked GL context, so the
handoff uses `glFlush` rather than blocking on `glFinish`. A future
multi-context implementation would require an explicit fence.

```sh
WGPU_BACKEND=gl \
PLICO_VIDEO_PROBE_FRAMES=90 \
PLICO_VIDEO_PROBE_WIDTH=1280 PLICO_VIDEO_PROBE_HEIGHT=720 \
cargo run --release -p plico-video --features mpv-wgpu-gl \
  --example gpu_probe -- /tmp/plico-video-h264.mp4
```

On the same Intel ARL/Mesa machine, both paths produced 90 non-black 1280x720
frames. A single warm run measured 24% process CPU for the HAL-import path and
29% for staging; wall time was 3.62s versus 3.63s and RSS was approximately
307 MiB for both. These short samples establish functional sharing, not a
general performance claim.

This is zero-copy only across the **libmpv output texture -> Plico compositor**
boundary. The probe logged `vaapi-copy`, because libmpv could not create a VA
display from the headless EGL context, so decode -> libmpv GL rendering was not
zero-copy on this run. Windowed playback now passes the host's X11/Wayland
display to libmpv; `Snapshot::hwdec` exposes the resulting decoder mode for
verification. A DMA-BUF/Vulkan backend remains a separate future path.

## Vulkan DMA-BUF import probe

The opt-in `plico-wgpu/vulkan-dmabuf` feature proves that native Linux external
memory can enter the ordinary Plico compositor without replacing the renderer.
The probe allocates a real linear ARGB8888 buffer through GBM on a DRM render
node, writes a deterministic pattern, imports its DMA-BUF fd into the Vulkan
device, wraps it as a `wgpu::Texture`, and draws it through `ExternalSurface`.

```sh
cargo run --release -p plico-wgpu --features vulkan-dmabuf \
  --example dmabuf-probe
```

On the Intel ARL machine the 256x256 byte-exact probe passed. The adopted
device reported both DMA-BUF external memory and external semaphore-fd support.
A warm invocation took approximately 0.10s and 131 MiB RSS; this is a
correctness/capability probe, not a throughput benchmark. The feature is not in
Plico's default dependency or device path.

This first probe is deliberately single-plane. VAAPI normally exports NV12 or
P010 with multiple plane layouts, so decoder integration still needs a small
raw-ash import boundary plus plane-aware sampling and explicit producer/consumer
synchronization. It does not require replacing Plico's wgpu renderer.

### VA-API decoder output for remote desktop

The Linux probe reads encoded H.264 through `h264parse ! vah264dec ! appsink`.
It checks the backing memory of every output buffer and prints the negotiated
DRM format and the first frame's plane layout without mapping pixels. The
appsink advertises `GstVideoMeta` in its allocation query. On GStreamer 1.26.2,
requesting DMA-BUF without offering this metadata failed to negotiate.

```sh
ffmpeg -f lavfi -i testsrc2=size=3840x2160:rate=60 -frames:v 120 \
  -pix_fmt yuv420p -c:v libx264 -preset ultrafast -f h264 /tmp/plico-4k60.h264
cargo run --locked -p plico-video --features gstreamer --example decoder_memory_probe -- \
  /tmp/plico-4k60.h264 dma-buf
cargo run --locked -p plico-video --features gstreamer --example decoder_memory_probe -- \
  /tmp/plico-4k60.h264 nv12
WGPU_ADAPTER_NAME=Intel cargo run --locked -p plico-wgpu --features vulkan-dmabuf \
  --example dmabuf-probe -- 0x0100000000000009
```

On Intel ARL, both runs in DMA-BUF mode received all 120 frames as tiled NV12
with DRM modifier `0x0100000000000009`, one memory object, plane offsets
`[0, 8355840]`, and strides `[3840, 3840]`. Both raw NV12 runs received
120 frames without DMA-BUF memory. Neither path maps the output, so the
timings exclude downloads on map, uploads to wgpu, composition and display.

Mesa 25.0.7 on the same Intel adapter reports that this modifier is importable
into a sampled native NV12 Vulkan image with two memory planes. The RTX 5080
does not advertise this Intel modifier. Select the same GPU for decode and
rendering, and check their negotiated format before choosing the import path.
The Vulkan query does not import a decoder buffer. Importing both plane
layouts, synchronizing ownership, and returning the buffer to the decoder
after rendering remain open.

## Persistent host player and separate audio

`Player::with_options(PlayerOptions { .. })` creates an idle host player. Keep
its `VideoSurface` mounted and call `load(video_url, Some(audio_url))` to replace
media without replacing the widget or its wake callback. `open` remains the
single-file convenience entry point. `PlayerOptions` also supports a referrer
and user agent, for services that require those request headers. Volume is a
normalized 0..=1 value; snapshots expose loading, EOF, volume and decoded audio
channel count. External audio is added after mpv reports the video file loaded.

The bilimini Plico frontend exercised actual Bilibili DASH video plus separate
audio with the Skia Vulkan renderer: recommendations and covers loaded, selecting
a video switched to a compact window, and an inspected screenshot showed actual
video and playback controls. A null audio device was used for the automated
manual run; decoding reported two channels, but audible A/V synchronization was
not certified. These results do not validate Vello playback, hardware decoding,
HDR or zero-copy video integration.
