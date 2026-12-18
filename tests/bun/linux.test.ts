import { beforeAll, test } from "bun:test";
import { cargoTestCommand } from "./process";
import {
  gpuCases,
  liveWindow,
  nativeTests,
  nativeTimeout,
} from "./native/commands";
import { cargoPassed, NativeReport, windowPassed } from "./native/report";

let report: NativeReport;
const {
  DISPLAY,
  WAYLAND_DISPLAY,
  XDG_SESSION_TYPE,
  PLICO_LINUX_CHECK_REPORT_DIR,
} = process.env;
const x11 = DISPLAY ? [] : ["xvfb-run", "-a"];

beforeAll(() => {
  if (process.platform !== "linux")
    throw new Error("Native Linux tests require Linux");
  if (!DISPLAY && !Bun.which("xvfb-run")) {
    throw new Error("Linux X11 fixtures require DISPLAY or xvfb-run");
  }
  report = new NativeReport("linux", PLICO_LINUX_CHECK_REPORT_DIR, [
    Bun.spawnSync(["uname", "-srmo"]).stdout.toString().trim(),
    `Display: DISPLAY=${DISPLAY || "unset"} WAYLAND_DISPLAY=${WAYLAND_DISPLAY || "unset"} XDG_SESSION_TYPE=${XDG_SESSION_TYPE || "unset"}`,
    "Scope: portal recovery, shared host, X11 resize, GPU damage/idle recovery and opaque window lifecycle.",
    "Not covered: high-refresh pacing, fractional scaling, compositor occlusion, input latency, RSS or desktop settings-panel integration.",
  ]);
});

const stages: [string, string[]][] = [
  ["host", nativeTests("plico-shell", "wgpu")],
  [
    "portal",
    [
      "dbus-run-session",
      "--",
      ...nativeTests("plico-shell", "wgpu", "linux_preferences", true),
    ],
  ],
  [
    "portal display idle inhibition",
    [
      "dbus-run-session",
      "--",
      ...nativeTests(
        "plico-shell",
        "wgpu",
        "portal_idle_request_closes_without_response_and_cancels_pending_calls",
        true,
      ),
    ],
  ],
  ...[
    ["x11-clipboard", "x11_clear_only_relinquishes"],
    ["x11-lazy-clipboard", "x11_lazy_clipboard"],
    ["x11-clipboard-without-xres", "x11_clear_requires_verifiable"],
  ].map(([name, filter]): [string, string[]] => [
    name,
    [
      "env", "-u", "WAYLAND_DISPLAY", "xvfb-run", "-a",
      ...(name === "x11-clipboard-without-xres" ? ["-s", "-screen 0 640x480x24 -extension X-Resource"] : []),
      ...cargoTestCommand(["-p", "plico-shell", "--no-default-features", "--features", "x11-clipboard",
        "--lib", filter, "--", "--ignored", "--test-threads=1"]),
    ],
  ]),
  [
    "x11-host",
    [
      ...x11,
      ...nativeTests(
        "plico-shell",
        "wgpu",
        "native_resize_uses_latest_extent",
        true,
      ),
    ],
  ],
  [
    "x11-surface",
    [
      ...x11,
      ...nativeTests(
        "plico-wgpu",
        "window,system-text",
        "native_surface_resize_waits",
        true,
      ),
    ],
  ],
];
for (const [name, filter] of [
  ...gpuCases,
  ["idle-target-gpu", "trimming_idle_target"],
]) {
  stages.push([
    name,
    nativeTests("plico-wgpu", "window,system-text", filter, true),
  ]);
}
for (const [name, command] of stages) {
  test(name, () => report.stage(name, command, cargoPassed), nativeTimeout);
}
test(
  "live-window",
  () =>
    report.stage("live-window", liveWindow, (output) =>
      windowPassed(output).join("\n"),
    ),
  nativeTimeout,
);
