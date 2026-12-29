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
export BIN
BIN=$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/global_hotkeys")
source scripts/wayland-test-bus.sh
unset DISPLAY SESSION_MANAGER NO_AT_BRIDGE AT_SPI_BUS_ADDRESS XDG_ACTIVATION_TOKEN
export WAYLAND_DISPLAY=plico-nested XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland
wayland_test_bus private-home <<'SESSION'
[[ "$HOME" == "$XDG_RUNTIME_DIR" && "$XDG_DATA_HOME" == "$HOME/data" ]]
mkdir -p "$XDG_DATA_HOME/applications"
cat >"$XDG_DATA_HOME/applications/plico-hotkeys.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=Plico Hotkeys
Exec="$BIN"
ENTRY
source scripts/wayland-test-kwin.sh
dbus-monitor --session \
    "type='method_call',interface='org.freedesktop.host.portal.Registry',member='Register'" \
    "type='method_call',interface='org.freedesktop.portal.GlobalShortcuts'" \
    >"$OUT/shortcuts.log" 2>&1 &
monitor=$!
trap 'kill "$monitor" "$wm" ${app:-} 2>/dev/null || true; wait "$monitor" "$wm" || true' EXIT
for _ in {1..100}; do
    if grep -q 'member=NameAcquired' "$OUT/shortcuts.log"; then break; fi
    kill -0 "$monitor"
    sleep .05
done
grep -q 'member=NameAcquired' "$OUT/shortcuts.log"
wait_for() {
    for _ in {1..200}; do
        if awk -v pattern="$1" -v count="${2:-1}" -v regex="${3:-0}" '
            { n += (regex ? $0 ~ pattern : index($0, pattern) > 0) }
            END { exit n < count }
        ' "$log"; then
            return
        fi
        kill -0 "$app"
        sleep .05
    done
    echo "Missing $1 in $log" >&2
    exit 1
}
for launch in 1 2; do
    log="$OUT/app-$launch.log"
    WAYLAND_DEBUG=client "$BIN" >"$log" 2>&1 &
    app=$!
    wait_for 'registered: Ctrl+Shift+K'
    wait_for 'registered: Ctrl+Shift+L'
    wait_for 'set_destination(560, 240)'
    fakeland ctl wait settled
    for cycle in {1..4}; do
        fakeland ctl key ctrl+shift+k
        wait_for 'global activation: hidden=true' "$cycle"
        fakeland ctl key ctrl+shift+l
        wait_for 'window state: hidden=true' "$cycle"
        fakeland ctl key ctrl+shift+k
        wait_for 'global activation: hidden=false' "$cycle"
        wait_for 'set_destination(560, 240)' "$((cycle + 1))"
        wait_for 'wl_keyboard#[0-9]+[.]enter[(]' "$((cycle + 1))" 1
    done
    [[ $(grep -c '^global activation:' "$log") == 8 ]]
    [[ $(grep -c '^window state:' "$log") == 4 ]]
    grep -E 'xdg_toplevel#[0-9]+\.destroy\(' "$log"
    grep -E '^(global activation|window state):' "$log"
    cp "$XDG_CONFIG_HOME/kglobalshortcutsrc" "$OUT/config-$launch"
    awk '
        /^\[/ { group = $0 }
        /^\[token_ashpd_/ { exit 1 }
        group == "[plico-hotkeys]" && /^_k_friendly_name=Plico Hotkeys$/ { name++ }
        /^(toggle-window|log-state)=/ && group != "[plico-hotkeys]" { exit 1 }
        /^toggle-window=Ctrl\+Shift\+K,/ { toggle++ }
        /^log-state=Ctrl\+Shift\+L,/ { logstate++ }
        END { if (name != 1 || toggle != 1 || logstate != 1) exit 1 }
    ' "$OUT/config-$launch"
    kill "$app"
    wait "$app" || true
    unset app
done
# Each launch gets one identified session. The second restores both bindings.
[[ $(grep -c 'string "plico-hotkeys"' "$OUT/shortcuts.log") == 2 ]]
[[ $(grep -c 'member=CreateSession' "$OUT/shortcuts.log") == 2 ]]
[[ $(grep -c 'member=BindShortcuts' "$OUT/shortcuts.log") == 1 ]]
grep -Eq 'string "wayland:[^"]+"' "$OUT/shortcuts.log"
SESSION
