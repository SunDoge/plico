#!/usr/bin/env python3
"""Check workspace members without recursively scanning vendor or reference crates."""
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
    cwd=ROOT,
    text=True,
))
members = set(metadata["workspace_members"])
manifests = sorted(
    package["manifest_path"]
    for package in metadata["packages"]
    if package["id"] in members
)
if not manifests:
    sys.exit("No workspace members found")


# Keep the portable declaration stack and backend contracts below hosts. Cargo
# rejects cycles, but it does not stop a low layer from directly reaching into
# one higher layer and permanently reversing ownership.
forbidden = {
    "plico": {
        "plico-renderer", "plico-app-host",
        "plico-wgpu", "plico-shell", "plico-desktop",
    },
    "plico-text": {
        "plico", "plico-native", "plico-renderer", "plico-tree", "plico-app-host",
        "plico-wgpu", "plico-shell", "plico-desktop", "wgpu", "winit", "parley", "swash",
    },
    "plico-renderer": {
        "plico-app-host", "plico-wgpu",
        "plico-shell", "plico-desktop",
    },
    "plico-app-host": {"plico-wgpu", "plico-shell", "plico-desktop", "rmp-serde"},
    "plico-wgpu": {"plico-app-host", "plico-shell", "plico-desktop"},
    "plico-shell": {"plico-app-host", "plico-desktop"},
}
violations = []
for package in metadata["packages"]:
    name = package["name"]
    dependencies = package["dependencies"]
    for dep in dependencies:
        # Metadata resolves aliases and inherited workspace settings. Keep dev
        # dependencies that add features or need a different target or source.
        if dep["kind"] == "dev" and {**dep, "kind": None} in dependencies:
            violations.append(f"{name} repeats normal dependency {dep['name']} in dev-dependencies")
        if dep["kind"] is None and dep["name"] in forbidden.get(name, ()):
            violations.append(f"{name} must not depend on higher layer {dep['name']}")
if sys.platform.startswith("linux"):
    # Bevy's example host is external. Check the Plico desktop runtime itself.
    for platform, target in [("Linux", []), ("Windows", ["--target", "x86_64-pc-windows-msvc"])]:
        tree = subprocess.check_output(
            ["cargo", "tree", "--locked", *target, "-p", "plico-desktop", "--edges", "normal",
             "--prefix", "none", "--format", "{p}"], cwd=ROOT, text=True,
        )
        if any(line.startswith(("winit ", "winit-")) for line in tree.splitlines()):
            violations.append(f"{platform} desktop must use native window drivers without Winit")
if violations:
    sys.exit("Workspace dependency layering failed:\n" + "\n".join(violations))
print("Workspace dependency layering holds.")

# Explicit manifest paths prevent machete's recursive directory walk from
# entering nested workspace exclusions.
sys.exit(subprocess.run(
    ["cargo-machete", "--with-metadata", *manifests], cwd=ROOT,
).returncode)
