#!/usr/bin/env bash
# KWin's GlobalShortcuts portal can write settings, so isolate its home before D-Bus starts.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v dbus-monitor >/dev/null
cargo build --locked --profile ci -p plico-shell --example global_hotkeys --features global-hotkeys
mkdir -p reports
out=$(mktemp -d "$PWD/reports/wayland-portal.XXXXXXXX")
echo "Captures: $out"
source scripts/wayland-test-session.sh 1 960x720
export OUTER="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" OUT="$out"
export BIN="${CARGO_TARGET_DIR:-target}/ci/examples/global_hotkeys"
source scripts/wayland-test-bus.sh
unset DISPLAY SESSION_MANAGER NO_AT_BRIDGE AT_SPI_BUS_ADDRESS XDG_ACTIVATION_TOKEN
export WAYLAND_DISPLAY=plico-nested XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland
wayland_test_bus private-home <<'SESSION'
source scripts/wayland-test-kwin.sh
dbus-monitor --session "type='method_call',interface='org.freedesktop.portal.GlobalShortcuts',member='BindShortcuts'" >"$OUT/shortcuts.log" 2>&1 &
monitor=$!
trap 'kill "$monitor" "$wm" ${app:-} 2>/dev/null || true; wait "$monitor" "$wm" || true' EXIT
for _ in {1..100}; do
    if grep -q 'member=NameAcquired' "$OUT/shortcuts.log"; then break; fi
    kill -0 "$monitor"
    sleep .05
done
grep -q 'member=NameAcquired' "$OUT/shortcuts.log"
WAYLAND_DEBUG=client "$BIN" >"$OUT/app.log" 2>&1 &
app=$!
wait_for() {
    for _ in {1..200}; do
        if awk -v pattern="$1" -v count="${2:-1}" -v regex="${3:-0}" '
            { n += (regex ? $0 ~ pattern : index($0, pattern) > 0) }
            END { exit n < count }
        ' "$OUT/app.log"; then
            return
        fi
        kill -0 "$app"
        sleep .05
    done
    echo "Missing $1 in $OUT/app.log" >&2
    exit 1
}
wait_for 'registered: Ctrl+Shift+K'
grep -Eq 'string "wayland:[^"]+"' "$OUT/shortcuts.log"
wait_for 'set_destination(560, 240)'
fakeland ctl wait settled
for cycle in {1..4}; do
    fakeland ctl key ctrl+shift+k
    wait_for 'global activation: hidden=true' "$cycle"
    fakeland ctl key ctrl+shift+k
    wait_for 'global activation: hidden=false' "$cycle"
    wait_for 'set_destination(560, 240)' "$((cycle + 1))"
    wait_for 'wl_keyboard#[0-9]+[.]enter[(]' "$((cycle + 1))" 1
done
[[ $(grep -c '^global activation:' "$OUT/app.log") == 8 ]]
grep -E 'xdg_toplevel#[0-9]+\.destroy\(' "$OUT/app.log"
grep '^global activation:' "$OUT/app.log"
SESSION
