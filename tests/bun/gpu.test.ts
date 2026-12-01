import { cargoTest } from "./suite";

cargoTest(
  "wgpu pixel snapping, analytic clips, and shadows",
  "-p",
  "plico-wgpu",
  "--test",
  "pixel_snap",
  "--test",
  "analytic_clips",
  "--test",
  "shadows",
  "--",
  "--ignored",
  "--skip",
  "profile_",
  "--test-threads=1",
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
