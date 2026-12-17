#!/usr/bin/env bash
# Run under xvfb-run after building nex. No real user sessions or settings.
set -eu
root=$(mktemp -d)
export SHELL=/bin/sh WINIT_UNIX_BACKEND=x11 WAYLAND_DISPLAY="" PLICO_TEST_APP_DATA_ROOT="$root"
export TMUX_TMPDIR="$root"
unset TMUX
name="smoke-$$"
cleanup() {
    if [[ -n ${pid:-} ]]; then kill "$pid" 2>/dev/null || true; fi
    tmux -L "plico-nex-$name" kill-server 2>/dev/null || true
    rm -rf "$root"
}
trap cleanup EXIT
start() {
    target/debug/nex --workspace "$name" &
    pid=$!
    win=$(timeout 10 xdotool search --sync --onlyvisible --pid "$pid" --name '^Nex' | head -1)
    test -n "$win"
    xdotool windowfocus --sync "$win"
    sleep 1
}
stop() {
    xdotool mousemove --window "$win" 29 33 click 1
    timeout 6 tail --pid="$pid" -f /dev/null
    wait "$pid"
    pid=
}
probe() {
    xdotool type --clearmodifiers --delay 12 "echo \$\$ >$root/$1"
    xdotool key Return
    for _ in {1..60}; do
        if [[ -s "$root/$1" ]]; then return; fi
        sleep 0.05
    done
    echo "Missing shell output: $1" >&2
    exit 1
}
start
probe left
xdotool key ctrl+shift+d
sleep .5
probe right
if cmp -s "$root/left" "$root/right"; then echo "Expected independent shells" >&2; exit 1; fi
stop
start
probe restored
cmp "$root/right" "$root/restored"
xdotool key ctrl+shift+w
sleep .5
probe remaining
cmp "$root/left" "$root/remaining"
stop
echo 'Split and both shells survived window recreation.'
