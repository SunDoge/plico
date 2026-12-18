#!/usr/bin/env bash
# Run from the repository root. Use an isolated socket even on a live desktop.
set -euo pipefail
command -v fakeland >/dev/null
cargo build --locked --release -p plico-window-wayland --example wayland-counter
bin=$(realpath "${CARGO_TARGET_DIR:-target}/release/examples/wayland-counter")
mkdir -p reports
cd "$(mktemp -d reports/wayland-counter.XXXXXXXX)"
echo "Captures: $PWD"
unset WAYLAND_SOCKET
export WAYLAND_DISPLAY=plico-wl-$$
export FAKELAND_SOCKET="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY.sock"
fakeland serve --window-policy floating:560x380 --output 1920x1080@120 \
    --scale "${1:-1.75}" --no-a11y --socket "$FAKELAND_SOCKET" \
    --socket-name "$WAYLAND_DISPLAY" >server.log 2>&1 &
server=$!
cleanup() {
    if [[ -n ${app:-} ]]; then kill "$app" 2>/dev/null || true; fi
    kill "$server" 2>/dev/null || true
    wait "$server" || true
}
trap cleanup EXIT
for _ in {1..100}; do
    [[ -S "$FAKELAND_SOCKET" ]] && break
    sleep .05
done
WAYLAND_DEBUG=client timeout 20 "$bin" >app.log 2>&1 &
app=$!
for _ in {1..100}; do
    grep -q 'set_destination(560, 380)' app.log && break
    sleep .05
done
grep -q 'set_destination(560, 380)' app.log
sleep .2
fakeland ctl shot --window focused first.png
for w in {565..610..5}; do
    fakeland ctl window resize "${w}x$((380+(w-560)/2))"
    sleep .035
done
fakeland ctl window resize 615x405
sleep .2
fakeland ctl click --window focused 110 135
fakeland ctl click --window focused 35 180
fakeland ctl click --window focused 120 223
fakeland ctl type hello
fakeland ctl key BackSpace
fakeland ctl key Tab
fakeland ctl move --window focused 15 15
sleep .3
fakeland ctl shot --window focused after.png
for size in 530x375 404x320 560x380; do
    fakeland ctl window resize "$size"
    sleep .18
    fakeland ctl shot --window focused "$size.png"
done
# Verify live preferred-scale changes on a hotplugged output, then
# unplug it with the surface still mapped and present on the original.
check_scale() {
    local start
    start=$(wc -l <app.log)
    fakeland ctl set-output --output "$1" --scale "$2"
    for _ in {1..100}; do
        if tail -n "+$((start+1))" app.log | grep -F "set_source(0.00000000, 0.00000000, $3.00000000, $4.00000000)" >/dev/null; then
            return
        fi
        sleep .025
    done
    echo "No new ${3}x${4} viewport at scale $2" >&2
    exit 1
}
fakeland ctl add-output HDMI-2:1920x1080@60 --scale 2
fakeland ctl window float 100,50,560,380 --window focused
fakeland ctl window output 2
check_scale 2 1.5 840 570
check_scale 2 2 1120 760
fakeland ctl remove-output 2
fakeland ctl window float 80,50,560,380 --window focused
check_scale 1 1.375 770 523
fakeland ctl window close
wait "$app"
unset app
grep -q 'set_destination(615, 405)' app.log
grep -Eq 'zwp_text_input_v3#[0-9]+\.enable' app.log
grep -q 'set_cursor_rectangle(' app.log
grep -q 'set_surrounding_text("hello", 5, 5)' app.log
grep -q 'set_surrounding_text("hell", 4, 4)' app.log
grep -Eq 'zwp_text_input_v3#[0-9]+\.disable' app.log
grep -q 'set_destination(404, 320)' app.log
if cmp -s first.png 560x380.png; then
    echo 'No visible change after input' >&2
    exit 1
fi
