#!/usr/bin/env python3
"""Guard production Cargo graphs independently of dev features and linker pruning."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
LINUX = "x86_64-unknown-linux-gnu"
# Run on Linux so build scripts and proc macros always have the same host.
# Each invocation selects one consumer. Selecting several would unify features.
BUDGETS = {
    ("plico-ui", LINUX): 172,
    ("plico-desktop", LINUX): 370,
    ("plico-desktop", "x86_64-pc-windows-msvc"): 273,
    ("plico-desktop", "aarch64-apple-darwin"): 255,
}
OPTIONAL = {
    "notify", "notify-rust", "libjpeg-turbo-rs", "webview2-com", "webkit2gtk",
    "objc2-web-kit", "objc2-user-notifications", "plico-video", "gstreamer",
    "plico-app-host", "plico-tyle", "tyle", "tyle-compiler", "winit",
}
HOST = {"plico-shell", "plico-desktop", "plico-wgpu", "wgpu"}


def packages(root, target):
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "--color", "never", "--target", target,
        "-p", root, "--edges", "normal,build", "--prefix", "none", "--format", "{p}",
    ], cwd=ROOT, text=True)
    # Ignore Cargo's path, proc-macro and repeated-subtree annotations.
    return {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}


def main():
    failures = []
    report = {}
    for (root, target), limit in BUDGETS.items():
        graph = packages(root, target)
        names = {name for name, _ in graph}
        label = f"{root}/{target}"
        required = {root, "plico-tree", "plico-renderer"}
        denied = OPTIONAL.copy()
        if root == "plico-ui":
            denied.update(HOST)
        else:
            required.update(HOST)
        print(f"{label}: {len(graph)}/{limit} packages")
        report[label] = {"limit": limit, "packages": sorted(" ".join(p) for p in graph)}
        if required - names:
            failures.append(f"{label} missing expected packages {sorted(required - names)}")
        if denied & names:
            failures.append(f"{label} pulled in optional packages {sorted(denied & names)}")
        if len(graph) > limit:
            failures.append(f"{label} has {len(graph)} packages, budget {limit}")
    output = ROOT / "reports/ui-dependencies.json"
    output.parent.mkdir(exist_ok=True)
    output.write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        raise SystemExit("\n".join(failures) + f"\nInspect {output} and cargo tree -i PACKAGE.")


if __name__ == "__main__":
    main()
