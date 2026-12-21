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
if [[ -z ${WASM_BINDGEN:-} ]] && command -v mise >/dev/null; then
    bindgen=$(mise which wasm-bindgen --tool "github:wasm-bindgen/wasm-bindgen@$bindgen_version" 2>/dev/null) || bindgen=wasm-bindgen
fi
if ! installed=$("$bindgen" --version 2>/dev/null) || [[ "$installed" != "wasm-bindgen $bindgen_version" ]]; then
    printf 'Web Gallery requires wasm-bindgen %s (found: %s).\n' "$bindgen_version" "${installed:-missing}" >&2
    printf 'Install with: cargo install wasm-bindgen-cli --version %s --locked\n' "$bindgen_version" >&2
    exit 1
fi

build_bundle() {
    local feature=$1
    local output=$2
    cargo build --locked --profile web-gallery -p plico-web-host --no-default-features --features "$feature" --target wasm32-unknown-unknown
    mkdir -p "$output"
    "$bindgen" --target web --remove-name-section --out-dir "$output" \
        "$target_dir/wasm32-unknown-unknown/web-gallery/plico_web_host.wasm"
}

# Select one runtime per browser. Only the compatibility build needs wgpu-core
# and the WGSL-to-GLSL translator.
for suffix in "" "-gl"; do
    extra=${suffix:+,webgl}
    build_bundle "gallery$extra" "$gallery_out/pkg$suffix"
    build_bundle "component-previews$extra" "$gallery_out/previews$suffix"
    printf "\nexport const runtimeAsset = new URL('plico_web_host_bg.wasm', import.meta.url);\n" \
        >> "$gallery_out/previews$suffix/plico_web_host.js"
done
cp crates/plico-web-host/web/{index.html,main.js,text-input.js,input.js,frames.js,preview-runtime.js} "$gallery_out/"
cp backend/examples/web-preview/public/{DejaVuSans.ttf,FONT-LICENSE.txt} "$gallery_out/"
mkdir -p "$gallery_out/component-source"
find "$gallery_out/component-source" -maxdepth 1 -type f -name '*.rs' -delete
cp apps/gallery/src/component_preview/*.rs "$gallery_out/component-source/"
printf 'Serve with: python3 -m http.server 8080 --directory %q\n' "$gallery_out"
