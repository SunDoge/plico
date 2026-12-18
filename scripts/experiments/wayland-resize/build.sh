#!/usr/bin/env bash
# Build two isolated Linux binaries. Neither the checkout nor the Cargo
# registry is patched in place. Run from the Plico root.
set -euo pipefail
root=$(pwd)
here="$root/scripts/experiments/wayland-resize"
mkdir -p reports
out=$(mktemp -d "$root/reports/resize.XXXXXXXX")
echo "Experiment directory: $out"
mkdir "$out/src"
git ls-files -co --exclude-standard -z | rsync -a --from0 --files-from=- . "$out/src/"
cd "$out/src"
export CARGO_TARGET_DIR="${RESIZE_TARGET_DIR:-$root/reports/resize-target}"
winit=$(cargo metadata --locked --format-version 1 --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" |
    python3 -c 'import json,sys,os
print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"]
           if p["name"]=="winit-wayland" and p["version"]=="0.31.0-beta.4"))')
cp -R "$winit" winit-wayland
chmod -R u+w winit-wayland
args=(--release -p services-demo --features plico-desktop/profiling)
cargo build --locked "${args[@]}"
cp "$CARGO_TARGET_DIR/release/services-demo" "$out/exact"
patch --batch --fuzz=0 -p1 < "$here/viewport.patch"
cargo build --offline --config 'patch.crates-io.winit-wayland.path="winit-wayland"' "${args[@]}"
cp "$CARGO_TARGET_DIR/release/services-demo" "$out/reuse"
echo "Run bash $here/compare.sh $out"
