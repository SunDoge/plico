import { cargoTest, commandTest } from "./suite";

// The hosted Windows job pins the x64 MSVC host toolchain. Use its native
// target directory for checks and tests so Cargo can share their build inputs.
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

if (process.platform === "win32") {
  cargoTest(
    "native single-instance forwarding and cancellation",
    "-p", "plico-shell", "--no-default-features", "--lib", "single_instance::",
  );
  cargoTest("Media Foundation encodes and decodes real MP4 streams", "-p", "plico-render", "--lib", "output::media_foundation::tests::");
  cargoTest("native read-only Windows camera and microphone consent", "-p", "plico-permissionflow", "--test", "system");
  cargoTest(
    "native SQLite locking and audio output contracts",
    "-p", "plico-sqlite",
    "-p", "plico-audio",
    "--features", "plico-audio/output",
  );
}

// A hosted runner has its own interactive clipboard. Keep local test:windows
// runs from replacing whatever the developer has copied.
if (hostedMsvc) {
  cargoTest(
    "native Windows clipboard retains other processes' selections",
    "-p", "plico-shell", "--no-default-features", "--lib",
    "windows_clear_only_relinquishes", "--", "--ignored", "--test-threads=1",
  );
}
