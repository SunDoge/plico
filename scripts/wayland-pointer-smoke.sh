#!/usr/bin/env bash
set -euo pipefail
source scripts/wayland-test-session.sh 1
mkdir -p reports
out=$(mktemp -d reports/wayland-pointer.XXXXXXXX)
echo "$out"
WAYLAND_DEBUG=client timeout 120 mise run test:rust -- -p plico-window-wayland --test input -- pointer_lock_and_confine --exact --ignored --nocapture >"$out/client.log" 2>&1 &
app=$!
win=title:LockProbe
fakeland ctl wait window "$win" --timeout 90s
fakeland ctl wait settled "$win"
change() {
    fakeland ctl key "$1"
    for _ in {1..100}; do
        if grep -Eq "$2" "$out/client.log"; then return; fi
        sleep .02
    done
    tail -15 "$out/client.log"
    return 1
}
fakeland ctl move --window "$win" 100 100
change F1 'zwp_confined_pointer_v1#[0-9]+\.confined\('
fakeland ctl move --window "$win" 120 120
change F2 'zwp_locked_pointer_v1#[0-9]+\.locked\('
fakeland ctl move --window "$win" 134 112
change F3 'zwp_locked_pointer_v1#[0-9]+\.destroy\('
fakeland ctl move --window "$win" 140 110
fakeland ctl key Escape
wait "$app"
