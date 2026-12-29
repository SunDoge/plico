#!/usr/bin/env bash
# Check real compositor resize negotiation on an isolated KWin desktop.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p reports
out=$(mktemp -d "$PWD/reports/wayland-resize.XXXXXXXX")
echo "Captures: $out"
source scripts/wayland-test-session.sh 1 960x720
export OUTER="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" OUT="$out" BUILD_HOME="$HOME"
source scripts/wayland-test-bus.sh
unset DISPLAY SESSION_MANAGER NO_AT_BRIDGE AT_SPI_BUS_ADDRESS XDG_ACTIVATION_TOKEN
export WAYLAND_DISPLAY=plico-nested XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland
wayland_test_bus private-home <<'SESSION'
source scripts/wayland-test-kwin.sh
env -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME -u XDG_STATE_HOME \
    HOME="$BUILD_HOME" WAYLAND_DEBUG=client timeout 90 mise run test:rust -- -p plico-window-wayland \
    --test input -- resize_outside_content --exact --ignored --nocapture >"$OUT/app.log" 2>&1 &
app=$!
for _ in {1..1500}; do
    grep -q 'set_destination(560, 380)' "$OUT/app.log" && break
    kill -0 "$app"
    sleep .05
done
grep -q 'set_destination(560, 380)' "$OUT/app.log"
fakeland ctl wait settled
fakeland ctl move --window focused 450 270
sleep .15
fakeland ctl click --window focused 759 270
fakeland ctl drag --window focused 763 270 820 315
fakeland ctl wait settled
fakeland ctl key Escape
wait "$app"
grep -Fq '.set_app_id("dev.plico.ResizeProbe")' "$OUT/app.log"
if grep -Fq '"xdg_toplevel_icon_manager_v1"' "$OUT/app.log"; then
    grep -Fq '.add_buffer(wl_buffer' "$OUT/app.log"
    grep -Fq '.set_icon(xdg_toplevel' "$OUT/app.log"
fi
grep 'test result:' "$OUT/app.log"
SESSION
