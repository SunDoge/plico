import { cargoTest } from "./suite";

cargoTest(
  "mainline workspace tests",
  "--workspace",
  "--no-fail-fast",
  "--exclude",
  "plico-lvgl",
  "--exclude",
  "lvgl-esp32p4",
  "--exclude",
  "plico-fltk",
  "--exclude",
  "plico-bevy",
  "--features",
  "backend-settings/wgpu,plico-shell/global-hotkeys",
);
