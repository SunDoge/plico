#!/usr/bin/env python3
"""Guard production and headless test graphs independently of linker pruning."""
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
UNUSED_LAYOUT_FEATURES = {
    "taffy_tree", "block_layout", "float_layout", "flexbox_balance", "content_size",
}


def packages(root, target, *, headless_tests=False):
    edges = "normal,build,dev" if headless_tests else "normal,build"
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "--color", "never", "--target", target,
        "-p", root, "--edges", edges, "--prefix", "none", "--format", "{p}|{f}",
        *(["--no-default-features"] if headless_tests else []),
    ], cwd=ROOT, text=True)
    graph = set()
    layout_features = set()
    for line in tree.splitlines():
        package, features = line.removesuffix(" (*)").rsplit("|", 1)
        name, version = package.split()[:2]
        graph.add((name, version))
        if name == "taffy" and features:
            layout_features.update(features.split(","))
    return graph, layout_features


def graph_report(graph, layout):
    return {
        "packages": sorted(" ".join(p) for p in graph),
        "taffy_features": sorted(layout),
    }


def main():
    failures = []
    report = {}
    for (root, target), limit in BUDGETS.items():
        graph, layout = packages(root, target)
        names = {name for name, _ in graph}
        label = f"{root}/{target}"
        required = {root, "plico-tree", "plico-renderer"}
        denied = OPTIONAL.copy()
        if root == "plico-ui":
            denied.update(HOST)
            unused = layout & UNUSED_LAYOUT_FEATURES
            if unused:
                failures.append(f"{label} enabled unused Taffy features {sorted(unused)}")
        else:
            required.update(HOST)
        print(f"{label}: {len(graph)}/{limit} packages")
        report[label] = {"limit": limit, **graph_report(graph, layout)}
        if required - names:
            failures.append(f"{label} missing expected packages {sorted(required - names)}")
        if denied & names:
            failures.append(f"{label} pulled in optional packages {sorted(denied & names)}")
        if len(graph) > limit:
            failures.append(f"{label} has {len(graph)} packages, budget {limit}")
    # A dev-dependency is compiled even when its only user is a gated example.
    graph, layout = packages("gallery", LINUX, headless_tests=True)
    report["gallery/headless-tests"] = graph_report(graph, layout)
    forbidden = HOST | {"pollster", "tracing-subscriber", "usage-rs"}
    leaked = forbidden & {name for name, _ in graph}
    print(f"gallery/headless-tests: {len(graph)} packages")
    if leaked:
        failures.append(f"headless Gallery tests pulled in host or probe packages {sorted(leaked)}")
    output = ROOT / "reports/ui-dependencies.json"
    output.parent.mkdir(exist_ok=True)
    output.write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        raise SystemExit("\n".join(failures) + f"\nInspect {output} and cargo tree -i PACKAGE.")


if __name__ == "__main__":
    main()
