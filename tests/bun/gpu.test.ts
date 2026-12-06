import { cargoTest } from "./suite";

cargoTest(
  "wgpu pixel snapping, analytic clips, shadows, and retained style motion",
  "-p",
  "plico-wgpu",
  "--test",
  "pixel_snap",
  "--test",
  "analytic_clips",
  "--test",
  "shadows",
  "--test",
  "style_presentation",
  "--",
  "--ignored",
  "--skip",
  "profile_",
  "--test-threads=1",
);
cargoTest(
  "wgpu SVG atlas preserves pixels through recolor, rotation, and atlas pressure",
  "-p",
  "plico-wgpu",
  "--test",
  "svg_visibility",
  "--",
  "--ignored",
  "--skip",
  "profile_",
  "--test-threads=1",
);
cargoTest(
  "wgpu scroll copy matches full replay",
  "-p",
  "plico-wgpu",
  "--lib",
  "scene::scroll_reuse_tests",
  "--",
  "--include-ignored",
);

cargoTest(
  "desktop material and recording pixels",
  "-p",
  "plico-desktop",
  "--test",
  "materials",
  "--test",
  "preview_session",
  "--",
  "--include-ignored",
  "--test-threads=1",
);

cargoTest(
  "hosted widget scene fragments match full rendering",
  "-p",
  "plico-desktop",
  "--test",
  "capture_wgpu",
  "--",
  "hosted_scene_fragments_match_full_paint_pixels",
  "--ignored",
);

cargoTest(
  "wgpu texture lifetime and eviction",
  "-p",
  "plico-wgpu",
  "--lib",
  "renderer::image_liveness_tests",
  "--",
  "--include-ignored",
  "--skip",
  "profile_image_liveness_scan",
);

cargoTest(
  "wgpu defers mipmaps until an image is minified",
  "-p",
  "plico-wgpu",
  "--test",
  "image_mip_demand",
  "--",
  "--ignored",
  "--skip",
  "profile_",
);

cargoTest(
  "wgpu NV12 video pixels and retained compositing",
  "-p",
  "plico-wgpu",
  "--test",
  "video_planes",
  "--",
  "scene_nv12",
  "--ignored",
);

cargoTest(
  "capture reuses static GPU readbacks and invalidates mutable surfaces",
  "-p", "plico-desktop", "--lib", "capture::retained", "--", "--ignored",
);
cargoTest(
  "image sequences, video formats and soundtracks",
  "-p",
  "plico-render",
  "--test",
  "image_sequence",
  "--test",
  "soundtrack",
  "--test",
  "video_formats",
  "--",
  "--ignored",
);

cargoTest(
  "game loop, player input, camera geometry and pixel-aligned tiles",
  "-p", "plico-game", "--lib", "--test", "camera", "--", "--include-ignored",
);

if (process.platform === "linux") {
  cargoTest(
    "GStreamer frame ownership, packing and timeline notifications",
    "-p",
    "plico-video",
    "--features",
    "gstreamer-wgpu",
    "--lib",
  );
  cargoTest(
    "GStreamer NV12 playback and transparent video fallback",
    "-p",
    "plico-video",
    "--features",
    "gstreamer-wgpu",
    "--test",
    "gstreamer_playback",
    "--",
    "gstreamer_gpu",
    "--ignored",
  );
  cargoTest(
    "positioned glyph atlas preserves raster pixels",
    "-p", "plico-wgpu", "--lib", "--test", "glyph_atlas", "--", "--ignored", "positioned_glyph", "--skip", "profile_",
  );
  cargoTest(
    "GStreamer system video encoders and audio tracks",
    "-p",
    "plico-render",
    "--features",
    "linux-gstreamer",
    "--test",
    "linux_encoder",
    "--",
    "--include-ignored",
  );
}
