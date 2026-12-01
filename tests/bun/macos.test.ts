import { beforeAll, test } from "bun:test";
import {
  gpuCases,
  liveWindow,
  nativeTests,
  nativeTimeout,
} from "./native/commands";
import { cargoPassed, NativeReport, windowPassed } from "./native/report";

let report: NativeReport;
const mode = process.env.PLICO_MACOS_CHECK_MODE || "full";

beforeAll(() => {
  if (process.platform !== "darwin")
    throw new Error("Native macOS tests require macOS");
  if (mode !== "cpu" && mode !== "full") {
    throw new Error("PLICO_MACOS_CHECK_MODE must be full or cpu");
  }
  report = new NativeReport("macos", process.env.PLICO_MACOS_CHECK_REPORT_DIR, [
    `macOS: ${Bun.spawnSync(["sw_vers", "-productVersion"]).stdout.toString().trim()} (${process.arch})`,
    `Check mode: ${mode}`,
    mode === "cpu"
      ? "Scope: CoreText geometry/raster, paragraph cache, worker QoS and CPU scheduling."
      : "Scope: native text, raster/GPU reuse, host tests, opaque surface lifecycle and process memory samples.",
    "Not covered: rounded/translucent visuals, titlebar actions, ProMotion, OS-event queue identity or application RSS.",
  ]);
});

const stages: [string, string[]][] = [
  ["permissionflow", ["cargo", "test", "--locked", "--profile", "ci", "-p", "plico-permissionflow", "--features", "ui"]],
  ["sf-symbols", ["cargo", "test", "--locked", "-p", "plico-sf-symbols", "--lib"]],
  ["coretext", nativeTests("plico-native", "macos-text", "macos_text::")],
  ["vertical", nativeTests("plico-native", "vertical-text", "vertical::")],
  [
    "bridge",
    nativeTests("plico-wgpu", "window,system-text", "macos_paragraph::tests::"),
  ],
  [
    "surface-worker",
    nativeTests("plico-wgpu", "window,system-text", "surface_acquire::"),
  ],
  [
    "transaction-policy",
    nativeTests("plico-wgpu", "window,system-text", "transaction_policy::"),
  ],
  [
    "frame-pass",
    nativeTests("plico-wgpu", "window,system-text", "frame_pass::"),
  ],
];
if (mode === "cpu") {
  for (const [name, filter] of [
    ["transaction-wake", "transaction_wake_tests::"],
    ["frame-pacing", "frame_pacing::"],
    ["drawable-scheduling", "drawable_wait_suspends"],
    ["titlebar-policy", "titlebar_action::"],
  ]) {
    stages.push([name, nativeTests("plico-shell", "wgpu", filter)]);
  }
} else {
  for (const [name, filter] of [
    ["native-gpu", "macos_paragraph::gpu_tests::"],
    ...gpuCases,
  ]) {
    stages.push([
      name,
      nativeTests("plico-wgpu", "window,system-text", filter, true),
    ]);
  }
  stages.push(["host", nativeTests("plico-shell", "wgpu")]);
  stages.push([
    "sqlite-and-audio",
    ["cargo", "test", "--locked", "--profile", "ci", "-p", "plico-sqlite", "-p", "plico-audio", "--features", "plico-audio/output"],
  ]);
}
for (const [name, command] of stages) {
  test(name, () => report.stage(name, command, cargoPassed), nativeTimeout);
}
test(
  "nsh-native",
  () =>
    report.stage(
      "nsh-native",
      [
        "cargo",
        "check",
        "--color",
        "never",
        "--locked",
        "-p",
        "backend-settings",
        "--no-default-features",
        "--features",
        "nsh",
        "--all-targets",
      ],
      () => "(compile)",
    ),
  nativeTimeout,
);
if (mode === "full") {
  test(
    "live-window",
    () =>
      report.stage("live-window", liveWindow, (output) => {
        const result = windowPassed(output);
        const pattern =
          /^surface-memory: phase=(\S+) rss_bytes=\d+ footprint_bytes=\d+$/gm;
        const phases = new Set(
          Array.from(output.matchAll(pattern), (match) => match[1]),
        );
        for (const phase of [
          "startup",
          "initial",
          "warmup",
          "resized",
          "idle-trimmed",
          "idle-recovered",
          "hidden-trimmed",
          "hide-recovered",
        ]) {
          if (!phases.has(phase))
            throw new Error(`Live window memory sample missing: ${phase}`);
        }
        return [
          ...result,
          ...Array.from(output.matchAll(pattern), (match) => match[0]),
        ].join("\n");
      }),
    nativeTimeout,
  );
}
