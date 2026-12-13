# FFmpeg, libplacebo and Plico Vulkan probe

This standalone Linux experiment checks whether FFmpeg Vulkan hardware decoding,
libplacebo and Plico can pass frames as Vulkan images on one device. It uses the
actual `plico-wgpu` ExternalSurface and offscreen scene submission. The main
workspace has no new dependency or default feature for this probe.

## Run

Install a C compiler, pkg-config, the libplacebo and Vulkan development
packages, FFmpeg development packages (`libavformat`, `libavcodec`, and
`libavutil`), and a Vulkan driver. The tested versions are FFmpeg 7.1.6,
libplacebo 7.349.0, Vulkan headers 1.4.309 and wgpu 31.0.1.

From the repository root, build the probe and run the synthetic baseline.

```sh
CARGO_TARGET_DIR="$PWD/target" cargo build --manifest-path benchmarks/placebo-wgpu/Cargo.toml
PLICO_POWER_PREFERENCE=low timeout 35s target/debug/plico-placebo-probe
PLICO_POWER_PREFERENCE=high timeout 35s target/debug/plico-placebo-probe
```

With the Khronos Vulkan validation layer installed, also run both adapter
preferences with these settings. Use the same layer environment for video mode.

```sh
VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation \
VK_LAYER_ENABLES=VK_VALIDATION_FEATURE_ENABLE_SYNCHRONIZATION_VALIDATION_EXT \
PLICO_POWER_PREFERENCE=low timeout 40s target/debug/plico-placebo-probe
```

## Synthetic baseline

- A host-created Vulkan device enables host query reset in addition to wgpu's
  features. Both libraries submit to a single queue from the same thread.
- libplacebo wraps the wgpu-owned output image and verifies its Vulkan handle
  matches. One initial Plico render initializes wgpu's image state. After that,
  wgpu only samples the image and libplacebo hands it back in shader-read
  layout.
- A pair of timeline semaphores protects the producer write and consumer read
  in both directions. The producer submits before the consumer waits. There
  is no CPU fence wait, texture upload, or explicit copy between the libraries
  in the per-frame handoff.
- Alternating red and green inputs are uploaded once and scaled by libplacebo.
  The program checks the destination's center pixel on 16 sequential frames
  and the last frame of a 240-frame batch at each resolution. Plico image
  upload counters must stay unchanged. The readbacks target the final Plico
  output and are outside the timed batch.
- The measured time includes one GPU drain at the end, Plico scene submission,
  and its existing final blit. This offscreen synthetic result excludes
  decoding, audio, the window compositor and swapchain presentation.

## Measured results

Median of three 240-frame offscreen batches per resolution, with validation
disabled for timing:

| Adapter | 1920 × 1080 | 3840 × 2160 |
| --- | ---: | ---: |
| Intel ARL, Mesa 25.0.7 | 0.89 ms/frame | 3.68 ms/frame |
| RTX 5080, driver 620.70.10 | 0.10 ms/frame | 0.26 ms/frame |

Both adapters passed all pixel checks and reported zero Plico image uploads.
Separate runs with Khronos synchronization validation reported no errors.

## Hardware-decoded H.264

Use the FFmpeg CLI to generate a 30-frame, red/green alternating fixture with
B-frames. The probe uses the FFmpeg libraries for decoding.

```sh
ffmpeg -hide_banner -loglevel error \
  -f lavfi -i "nullsrc=s=1280x720:r=30,geq=lum='if(mod(N,2),145,81)':cb='if(mod(N,2),54,90)':cr='if(mod(N,2),34,240)'" \
  -frames:v 30 -c:v libx264 -preset fast -pix_fmt yuv420p \
  -colorspace smpte170m -color_range tv -y /tmp/plico-vulkan-probe.mp4

PLICO_POWER_PREFERENCE=high PLICO_PROBE_VIDEO=/tmp/plico-vulkan-probe.mp4 \
  PLICO_PROBE_VERIFY_ALTERNATING=1 timeout 35s target/debug/plico-placebo-probe
ANV_VIDEO_DECODE=1 PLICO_POWER_PREFERENCE=low PLICO_PROBE_VIDEO=/tmp/plico-vulkan-probe.mp4 \
  PLICO_PROBE_VERIFY_ALTERNATING=1 timeout 35s target/debug/plico-placebo-probe
```

Video mode requests a Vulkan 1.3 device with an H.264 decode queue and requires
`AV_PIX_FMT_VULKAN`. The tested Intel Mesa build needs `ANV_VIDEO_DECODE=1`
to expose the video queue. The probe stops with an explicit error if the
device lacks the required extensions. With a different H.264 input, omit
`PLICO_PROBE_VERIFY_ALTERNATING` to check image handles and output alpha
without requiring the fixture's colors. The probe processes the first 300
frames at most, as fast as it can.

For each decoded frame, libplacebo maps the original `AVVkFrame` and checks
each mapped plane's `VkImage` handle. FFmpeg's frame semaphores coordinate
decoder and renderer access. libplacebo then writes to the wgpu-owned image
already used by the synthetic probe. The only CPU pixel readback in video
mode is a verification sample from the final Plico output. The existing
libplacebo color conversion and Plico composition / final blit still run.

Both GPUs passed all 30 alternating-color frames at both output sizes with
Khronos synchronization validation enabled. Both also ran 240 frames of a
separate, changing 1080p60 H.264 test clip, with zero Plico texture uploads.
The motion clip took 1.92 / 4.26 ms per frame on Intel ARL and 0.75 / 0.73 ms
on RTX 5080 (1080p / 4K output, one run, including decode, cold start, and
verification readback). These are offscreen throughput measurements.
Audio, playback pacing, seek and window presentation are outside this probe.
