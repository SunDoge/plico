#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."

target_dir=${CARGO_TARGET_DIR:-target}
gallery_out="$target_dir/plico-web-host"
bindgen=${WASM_BINDGEN:-wasm-bindgen}
bindgen_version=$(awk '
    /^name = "wasm-bindgen"$/ {
        getline
        gsub(/"/, "", $3)
        print $3
        exit
    }
' Cargo.lock)
if [[ -z "$bindgen_version" ]]; then
    printf 'Could not find wasm-bindgen in Cargo.lock.\n' >&2
    exit 1
fi
if ! installed=$("$bindgen" --version 2>/dev/null) || [[ "$installed" != "wasm-bindgen $bindgen_version" ]]; then
    printf 'Web Gallery requires wasm-bindgen %s (found: %s).\n' "$bindgen_version" "${installed:-missing}" >&2
    printf 'Install with: cargo install wasm-bindgen-cli --version %s --locked\n' "$bindgen_version" >&2
    exit 1
fi

cargo build --locked --release -p plico-web-host --features gallery --target wasm32-unknown-unknown
mkdir -p "$gallery_out"
"$bindgen" --target web --remove-name-section --out-dir "$gallery_out/pkg" \
    "$target_dir/wasm32-unknown-unknown/release/plico_web_host.wasm"
cp crates/plico-web-host/web/{index.html,main.js,text-input.js,input.js,frames.js} "$gallery_out/"
cp backend/examples/web-preview/public/{DejaVuSans.ttf,FONT-LICENSE.txt} "$gallery_out/"
mkdir -p "$gallery_out/component-source"
cp apps/gallery/src/component_preview/*.rs "$gallery_out/component-source/"
printf 'Serve with: python3 -m http.server 8080 --directory %q\n' "$gallery_out"
