"""Run platform-specific surface probes and retain per-stage diagnostic logs."""

import os
import platform
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

from rust import CARGO_TEST, ROOT, run

WINDOW = "window,system-text"
GPU_CASES = [
    ("frame-planning-gpu", "abandoned_prepared_frames_preserve"),
    ("raster-window-gpu", "stable_native_raster_windows_preserve"),
    ("layer-owners-gpu", "encoded_layers_release_scene"),
    ("geometry-trim-gpu", "geometry_trim_releases"),
    ("cache-trim-gpu", "cache_trim_dispatches"),
]
LIVE_WINDOW = [
    "cargo",
    "run",
    "--color",
    "never",
    "--locked",
    "-p",
    "plico-wgpu",
    "--no-default-features",
    "--features",
    WINDOW,
    "--example",
    "surface-lifecycle",
]


def native(package, features, pattern=None, *, ignored=False):
    command = [
        "cargo",
        "test",
        "--color",
        "never",
        "--locked",
        "-p",
        package,
        "--no-default-features",
        "--features",
        features,
        "--lib",
    ]
    if pattern:
        command.append(pattern)
    command.append("--")
    if ignored:
        command.append("--ignored")
    return [*command, "--test-threads=1"]


def clipboard():
    # Use a disposable X server even when the developer has an active display.
    for name, pattern in [
        ("x11-clipboard", "x11_clear_only_relinquishes"),
        ("x11-lazy-clipboard", "x11_lazy_clipboard"),
        ("x11-clipboard-without-xres", "x11_clear_requires_verifiable"),
    ]:
        server = ["env", "-u", "WAYLAND_DISPLAY", "xvfb-run", "-a"]
        if name == "x11-clipboard-without-xres":
            server.extend(["-s", "-screen 0 640x480x24 -extension X-Resource"])
        yield (
            name,
            [
                *server,
                *CARGO_TEST,
                "-p",
                "plico-shell",
                "--features",
                "x11-clipboard",
                "--lib",
                pattern,
                "--",
                "--ignored",
                "--test-threads=1",
            ],
        )


def linux():
    # The shell needs a window driver. The portal tests also require linux-dbus.
    features = "wayland,x11,linux-dbus"
    yield "host", native("plico-shell", features)
    for name, pattern in [
        ("portal", "linux_preferences"),
        (
            "portal display idle inhibition",
            "portal_idle_request_closes_without_response_and_cancels_pending_calls",
        ),
    ]:
        yield name, ["dbus-run-session", "--", *native("plico-shell", features, pattern, ignored=True)]
    yield from clipboard()
    server = [] if os.getenv("DISPLAY") else ["xvfb-run", "-a"]
    yield (
        "x11-host",
        server + native("plico-shell", features, "native_resize_uses_latest_extent", ignored=True),
    )
    yield "x11-surface", server + native("plico-wgpu", WINDOW, "native_surface_resize_waits", ignored=True)
    for name, pattern in [*GPU_CASES, ("idle-target-gpu", "trimming_idle_target")]:
        yield name, native("plico-wgpu", WINDOW, pattern, ignored=True)
    yield "live-window", server + LIVE_WINDOW if not os.getenv("WAYLAND_DISPLAY") else LIVE_WINDOW


def macos(mode):
    yield "permissionflow", [*CARGO_TEST, "-p", "plico-permissionflow", "--features", "ui"]
    yield "sf-symbols", ["cargo", "test", "--locked", "-p", "plico-sf-symbols", "--lib"]
    yield "coretext", native("plico-text", "macos-text", "macos_text::")
    yield "vertical", native("plico-text", "vertical-text", "vertical::")
    yield "bridge", native("plico-text", "macos-text", "macos_paragraph::tests::")
    yield "surface-worker", native("plico-wgpu", WINDOW, "surface_acquire::")
    yield "transaction-policy", native("plico-wgpu", WINDOW, "transaction_policy::")
    yield "frame-pass", native("plico-wgpu", WINDOW, "frame_pass::")
    if mode == "cpu":
        for name, pattern in [
            ("transaction-wake", "transaction_wake_tests::"),
            ("frame-pacing", "frame_pacing::"),
            ("drawable-scheduling", "drawable_wait_suspends"),
            ("titlebar-policy", "titlebar_action::"),
        ]:
            yield name, native("plico-shell", "wgpu", pattern)
        return
    for name, pattern in [("native-gpu", "macos_paragraph::gpu_tests::"), *GPU_CASES]:
        yield name, native("plico-wgpu", WINDOW, pattern, ignored=True)
    yield "host", native("plico-shell", "wgpu")
    yield (
        "sqlite-and-audio",
        [*CARGO_TEST, "-p", "plico-sqlite", "-p", "plico-audio", "--features", "plico-audio/output"],
    )
    yield "live-window", LIVE_WINDOW


def window_result(output, check_memory):
    lines = output.splitlines()
    marker = next((line for line in lines if line.startswith("surface-lifecycle: PASS ")), None)
    if not marker:
        raise ValueError("Live window completion marker missing")
    result = [marker, *(line for line in lines if line.startswith("surface-adapter: "))]
    if check_memory:
        samples = re.findall(
            r"^surface-memory: phase=(\S+) rss_bytes=\d+ footprint_bytes=\d+$", output, re.MULTILINE
        )
        required = {
            "startup",
            "initial",
            "warmup",
            "resized",
            "idle-trimmed",
            "idle-recovered",
            "hidden-trimmed",
            "hide-recovered",
        }
        missing = required.difference(samples)
        if missing:
            raise ValueError(f"Live window memory samples missing: {sorted(missing)}")
        result.extend(line for line in lines if line.startswith("surface-memory: "))
    return "\n".join(result)


def info(*command):
    return subprocess.check_output(command, cwd=ROOT, text=True).strip()


def report(system, stages, details):
    stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H-%M-%S-%fZ")
    override = os.getenv(f"PLICO_{system.upper()}_CHECK_REPORT_DIR")
    directory = (
        Path(override) if override else ROOT / "reports" / f"{system}-native" / f"{stamp}-{os.getpid()}"
    )
    directory.mkdir(parents=True, exist_ok=True)
    print(f"Native check reports: {directory}", flush=True)
    status = info("git", "status", "--short")
    with (directory / "summary.txt").open("w", encoding="utf-8") as summary:
        print(
            f"Plico commit: {info('git', 'rev-parse', 'HEAD')}",
            f"Worktree: dirty (results include local changes)\n{status}" if status else "Worktree: clean",
            *details,
            f"Async surface setting: {os.getenv('PLICO_WGPU_ASYNC_SURFACE') or 'default'}",
            info("rustc", "--version"),
            info("cargo", "--version"),
            sep="\n",
            file=summary,
            flush=True,
        )
        for name, command in stages:
            print(f"Running {name}", flush=True)
            path = directory / f"{name}.log"
            live = name == "live-window"
            try:
                with path.open("wb") as log:
                    count = run(command, log=log, verify=not live)
                result = f"({count} {'test' if count == 1 else 'tests'})"
                if live:
                    result = window_result(path.read_text(errors="replace"), system == "macos")
            except (OSError, ValueError, subprocess.CalledProcessError, SystemExit) as error:
                print(f"FAIL {name}: {error}", file=summary)
                raise
            print(f"PASS {name} {result}", file=summary, flush=True)


def main(suite):
    if suite == "macos":
        if sys.platform != "darwin":
            raise SystemExit("Native macOS tests require macOS")
        mode = os.getenv("PLICO_MACOS_CHECK_MODE") or "full"
        if mode not in ("cpu", "full"):
            raise SystemExit("PLICO_MACOS_CHECK_MODE must be full or cpu")
        report(
            "macos",
            macos(mode),
            [
                f"macOS: {info('sw_vers', '-productVersion')} ({platform.machine()})",
                f"Check mode: {mode}",
                "Scope: CoreText, paragraph cache, worker QoS and CPU scheduling."
                if mode == "cpu"
                else "Scope: native text, raster/GPU reuse, host tests, opaque surface lifecycle and process memory samples.",
                "Not covered: rounded/translucent visuals, titlebar actions, ProMotion, OS-event queue identity or application RSS.",
            ],
        )
    elif suite in ("linux", "clipboard"):
        if sys.platform != "linux":
            raise SystemExit("Native Linux tests require Linux")
        display = " ".join(
            f"{key}={os.getenv(key) or 'unset'}" for key in ("DISPLAY", "WAYLAND_DISPLAY", "XDG_SESSION_TYPE")
        )
        report(
            "linux",
            clipboard() if suite == "clipboard" else linux(),
            [
                info("uname", "-srmo"),
                f"Display: {display}",
                "Scope: isolated X11 clipboard."
                if suite == "clipboard"
                else "Scope: portal recovery, shared host, X11 resize, GPU damage/idle recovery and opaque window lifecycle.",
                "Not covered: high-refresh pacing, fractional scaling, compositor occlusion, input latency, RSS or settings-panel integration.",
            ],
        )
    else:
        raise SystemExit(f"Unknown surface suite: {suite}")


if __name__ == "__main__":
    main(sys.argv[1])
