import { commandTest } from "./suite";

// The hosted Windows job pins the x64 MSVC host toolchain. Use its native
// target directory to match the installed MSVC toolchain.
const hostedMsvc = process.platform === "win32" && process.env.RUNNER_ENVIRONMENT === "github-hosted";
const base = [
  ...(process.platform === "win32" ? ["cargo"] : ["cargo", "xwin"]),
  "check",
  "--locked",
  "--profile",
  "ci",
  ...(hostedMsvc ? [] : ["--target", "x86_64-pc-windows-msvc"]),
];
commandTest("Windows MSVC workspace builds with wgpu", [
  ...base,
  "--workspace",
  "--exclude",
  "plico-lvgl",
  "--exclude",
  "lvgl-esp32p4",
  "--exclude",
  "plico-fltk",
  "--exclude",
  "plico-bevy",
  "--features",
  "backend-settings/wgpu,plico-shell/global-hotkeys,plico-audio/output",
  "--all-targets",
]);
commandTest("NSH native backend builds on Windows", [
  ...base,
  "-p",
  "backend-settings",
  "--no-default-features",
  "--features",
  "nsh",
  "--all-targets",
]);
commandTest("Bevy plugin builds for Windows MSVC", [
  ...base,
  "-p",
  "plico-bevy",
  "--lib",
]);
