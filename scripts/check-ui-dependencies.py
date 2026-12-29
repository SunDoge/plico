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
    ("plico-shadcn", LINUX): 173,
    ("plico-sakuga", LINUX): 172,
    ("plico-desktop", LINUX): 370,
    ("plico-desktop", "x86_64-pc-windows-msvc"): 273,
    ("plico-desktop", "aarch64-apple-darwin"): 255,
}
OPTIONAL = {
    "notify", "notify-rust", "libjpeg-turbo-rs", "webview2-com", "webkit2gtk",
    "objc2-web-kit", "objc2-user-notifications", "plico-video", "gstreamer",
    "plico-updater", "anvix-delta",
    "plico-app-host", "plico-tyle", "tyle", "tyle-compiler", "winit",
}
HOST = {"plico-shell", "plico-desktop", "plico-wgpu", "wgpu"}
UNUSED_LAYOUT_FEATURES = {
    "taffy_tree", "block_layout", "float_layout", "flexbox_balance", "content_size",
}


def packages(root, target, *, headless_tests=False, all_features=False):
    edges = "normal,build,dev" if headless_tests else "normal,build"
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "--color", "never", "--target", target,
        "-p", root, "--edges", edges, "--prefix", "none", "--format", "{p}|{f}",
        *(["--all-features"] if all_features else []),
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


def main():
    failures = []
    report = {}

    def check(label, deps, *, denied, required=(), limit=None):
        graph, layout = deps
        names = {name for name, _ in graph}
        report[label] = {
            "packages": sorted(" ".join(p) for p in graph),
            "taffy_features": sorted(layout),
        }
        budget = "" if limit is None else f"/{limit}"
        print(f"{label}: {len(graph)}{budget} packages")
        missing = set(required) - names
        if missing:
            failures.append(f"{label} missing expected packages {sorted(missing)}")
        if denied & names:
            failures.append(f"{label} pulled in optional packages {sorted(denied & names)}")
        if limit is not None:
            report[label]["limit"] = limit
            if len(graph) > limit:
                failures.append(f"{label} has {len(graph)} packages, budget {limit}")

    for (root, target), limit in BUDGETS.items():
        deps = packages(root, target)
        label = f"{root}/{target}"
        required = {root, "plico-tree", "plico-renderer"}
        denied = OPTIONAL.copy()
        # Desktop applications opt into each design system independently.
        denied.update({"plico-sakuga", "plico-shadcn"} - {root})
        if root == "plico-sakuga":
            denied.add("plico-ui")
        if root in {"plico-ui", "plico-sakuga", "plico-shadcn"}:
            denied.update(HOST)
            _, layout = deps
            unused = layout & UNUSED_LAYOUT_FEATURES
            if unused:
                failures.append(f"{label} enabled unused Taffy features {sorted(unused)}")
        else:
            required.update(HOST)
        check(label, deps, required=required, denied=denied, limit=limit)

    # A dev-dependency is compiled even when its only user is a gated example.
    check(
        "gallery/headless-tests", packages("gallery", LINUX, headless_tests=True),
        denied=HOST | {"pollster", "tracing-subscriber", "usage-rs"},
    )
    # Applying an Anvix delta requires neither the generator nor a GUI host.
    check(
        f"plico-updater/{LINUX}", packages("plico-updater", LINUX),
        required={"anvix-delta"}, denied=HOST | {"plico", "plico-tree", "anvix", "zstd", "zstd-sys", "usage-rs"},
    )
    # The desktop example owns the window. Even NV12 playback needs no host.
    check(
        f"plico-video/{LINUX}", packages("plico-video", LINUX, all_features=True),
        required={"gstreamer", "plico-wgpu"}, denied={"plico-shell", "plico-desktop", "glow"},
    )
    for target in ("aarch64-linux-android", "aarch64-apple-ios", "wasm32-unknown-unknown"):
        check(
            f"plico-video/{target}", packages("plico-video", target, all_features=True),
            denied=HOST | {"gstreamer", "glow"},
        )
    output = ROOT / "reports/ui-dependencies.json"
    output.parent.mkdir(exist_ok=True)
    output.write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        raise SystemExit("\n".join(failures) + f"\nInspect {output} and cargo tree -i PACKAGE.")


if __name__ == "__main__":
    main()
