"""Check the Android example and the renderer's platform dependencies."""

import subprocess

from rust import ROOT, TIMEOUT


def check_dependencies(target, forbidden, *args):
    lines = subprocess.check_output(
        [
            "cargo",
            "tree",
            "--locked",
            "--target",
            target,
            "-e",
            "normal",
            "--prefix",
            "none",
            "--format",
            "{p}",
            *args,
        ],
        cwd=ROOT,
        text=True,
        timeout=60,
    ).splitlines()
    unexpected = forbidden.intersection(line.partition(" ")[0] for line in lines)
    if unexpected:
        raise SystemExit(f"{target} {' '.join(args)} pulled in {sorted(unexpected)}")


if __name__ == "__main__":
    desktop = {"plico-desktop", "plico-shell", "arboard", "tray-icon", "rfd", "winit"}
    for target in ("aarch64-linux-android", "x86_64-linux-android"):
        subprocess.run(
            ["cargo", "check", "--locked", "--profile", "ci", "--target", target, "-p", "android-counter"],
            cwd=ROOT,
            check=True,
            timeout=TIMEOUT,
        )
        check_dependencies(target, desktop, "-p", "android-counter")
        check_dependencies(
            target, {"winit"}, "-p", "plico-wgpu", "--no-default-features", "--features", "surface"
        )
