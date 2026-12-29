#!/usr/bin/env bash
# Fakeland retains the initial touch focus during motion. Let nested KWin
# resolve the actual drag target instead of injecting directly into the peers.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports
OUT=$(mktemp -d "$PWD/reports/wayland-touch-drag.XXXXXXXX")
export OUT
echo "$OUT"
source scripts/wayland-test-session.sh 1 960x720 no-a11y touch
export OUTER="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" BUILD_HOME="$HOME"
source scripts/wayland-test-bus.sh
unset DISPLAY SESSION_MANAGER NO_AT_BRIDGE AT_SPI_BUS_ADDRESS XDG_ACTIVATION_TOKEN
export WAYLAND_DISPLAY=plico-nested XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland
wayland_test_bus private-home <<'SESSION'
mkdir -p "$XDG_CONFIG_HOME"
cat >"$XDG_CONFIG_HOME/kwinrulesrc" <<'RULES'
[General]
count=2
rules=1,2
[1]
title=DragReceiver
titlematch=1
position=560,240
positionrule=2
[2]
title=DragSender
titlematch=1
position=80,240
positionrule=2
RULES
source scripts/wayland-test-kwin.sh
peer() {
    env -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME -u XDG_STATE_HOME \
        HOME="$BUILD_HOME" WAYLAND_DEBUG=client timeout 100 mise run test:rust -- -p plico-window-wayland \
        --test drag -- --ignored --exact "$1" --nocapture >"$OUT/$1.log" 2>&1 &
    app=$!
    for _ in {1..1500}; do
        grep -q 'set_destination(320, 240)' "$OUT/$1.log" && return
        kill -0 "$app"
        sleep .05
    done
    return 1
}
peer receiver
receiver=$app
trap 'kill "$wm" "$app" "$receiver" 2>/dev/null || true; wait "$wm" || true' EXIT
peer sender
fakeland ctl wait settled
fakeland ctl shot --window focused "$OUT/peers.png"
touch_at() {
    fakeland ctl raw inject "{\"primitives\":[
        {\"type\":\"touch_$1\",\"id\":7,\"pos\":{\"type\":\"window\",\"x\":$2,\"y\":360}},
        {\"type\":\"touch_frame\"}]}" >/dev/null
}
touch_at down 180
for x in 200 240 380 520 640 690 740; do
    sleep .08
    touch_at motion "$x"
done
sleep .1
fakeland ctl raw inject '{"primitives":[{"type":"touch_up","id":7},{"type":"touch_frame"}]}' >/dev/null
for _ in {1..80}; do
    grep -q 'set_title("TransferComplete")' "$OUT/sender.log" && break
    sleep .05
done
grep -q 'set_title("TransferComplete")' "$OUT/sender.log"
serial=$(sed -nE 's/^.*wl_touch#[0-9]+\.down\(([0-9]+),.*/\1/p' "$OUT/sender.log")
[[ $serial =~ ^[0-9]+$ ]]
grep -Eq "wl_data_device#[0-9]+\.start_drag\(.*, $serial\)" "$OUT/sender.log"
fakeland ctl key alt+F4
sleep .3
fakeland ctl key alt+F4
wait "$receiver"
wait "$app"
SESSION
