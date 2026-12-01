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
  "desktop material pixels",
  "-p",
  "plico-desktop",
  "--test",
  "materials",
  "--",
  "--ignored",
  "--test-threads=1",
);
