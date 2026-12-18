#!/usr/bin/env bash
set -euo pipefail
here=$(dirname "$(realpath "$0")")
bin=$(realpath "${1:?Pass the directory printed by build.sh}")
cd "$(mktemp -d "$bin/results.XXXXXXXX")"
echo "Captures: $PWD"
run() (
    name=$1
    label=$2
    export WAYLAND_DISPLAY=plico-resize-$$
    export FAKELAND_SOCKET="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY.sock"
    export XDG_CONFIG_HOME="$PWD/config" XDG_DATA_HOME="$PWD/data"
    fakeland serve --window-policy floating:1228x828 --output 3840x2160@120 --scale 1.75 \
        --no-a11y --socket "$FAKELAND_SOCKET" --socket-name "$WAYLAND_DISPLAY" >"$label.server" 2>&1 &
    server=$!
    trap 'kill "$server" "${app:-$server}" 2>/dev/null || true; wait "$server" || true' EXIT
    sleep .5
    PLICO_FRAME_FILE="$PWD/$label.frames" PLICO_GPU_TIMER=1 RUST_LOG=warn \
        "$bin/$name" >"$label.log" 2>&1 &
    app=$!
    sleep 1.5
    fakeland ctl windows
    if [[ $label == shot* ]]; then
        for size in 1193x805 1157x783 1291x853; do
            fakeland ctl window resize "$size"
            sleep .09
            fakeland ctl shot --window focused "$label-$size.png"
            sleep .25
            fakeland ctl shot --window focused "$label-$size-settled.png"
        done
        fakeland ctl key Tab
        sleep .25
        fakeland ctl shot --window focused "$label-next.png"
    else
        for i in {1..96}; do
            j=$((i<=48 ? i : 96-i))
            fakeland ctl window resize "$((1228+j*5))x$((828+j*3))"
            sleep .006
        done
        sleep .4
    fi
    fakeland ctl window close
    wait "$app"
    grep -q '"kind":"end","dropped":0' "$label.frames"
    if [[ $name == reuse ]]; then grep RESTORE "$label.log"; fi
)
for name in exact reuse; do run "$name" shot-$name; done
for f in shot-exact-*.png; do cmp "$f" "${f/exact/reuse}"; done
for round in 1 2 3; do
    run exact "bench-$round-exact"
    run reuse "bench-$round-reuse"
done
duckdb -bail -csv < "$here/summary.sql"
