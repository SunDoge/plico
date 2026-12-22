#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ../../target
export CARGO_TARGET_DIR="$(realpath ../../target)"
export TYLE_IMAGE="$CARGO_TARGET_DIR/release/list.tyb"
out="$CARGO_TARGET_DIR/tyle-release"
mkdir -p "$out"
cp ../../Cargo.lock Cargo.lock
cargo run --release --no-default-features --features pack
wc -c "$TYLE_IMAGE"
cargo tree --locked --features vm,desktop -e normal,build > "$out/vm.tree"
if grep -q tyle-compiler "$out/vm.tree"; then exit 1; fi
for mode in rust source vm; do
    features=""
    if [[ "$mode" != rust ]]; then features="$mode"; fi
    cargo build --locked --release --features "${features:+$features,}desktop"
    strip -o "$out/$mode" "$CARGO_TARGET_DIR/release/tyle-release"
    if [[ "$mode" == vm ]]; then
        nm -C "$CARGO_TARGET_DIR/release/tyle-release" > "$out/vm.symbols"
        if grep -q tyle_compiler "$out/vm.symbols"; then exit 1; fi
    fi
    wc -c "$out/$mode"
    gzip -cn -9 "$out/$mode" | wc -c
    cargo build --locked --release --no-default-features --features "${features:+$features,}bench"
    cp "$CARGO_TARGET_DIR/release/tyle-release" "$out/$mode-bench"
done
runner=()
if [[ -n "${BENCH_CPU:-}" ]]; then runner=(taskset -c "$BENCH_CPU"); fi
for i in 1 2 3; do
    for mode in rust source vm; do
        "${runner[@]}" "$out/$mode-bench" | tee "$out/$mode-$i.csv"
    done
done
