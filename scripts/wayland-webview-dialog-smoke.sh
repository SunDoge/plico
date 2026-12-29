#!/usr/bin/env bash
# Verify GTK imports the Plico toplevel for both WebView dialog classes.
set -euo pipefail
cd "$(dirname "$0")/.."
for tool in fakeland kwin_wayland dbus-run-session; do command -v "$tool" >/dev/null; done
cargo build --locked --profile ci --example web_view --features linux-webview
app_bin=$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/web_view")
mkdir -p reports
out=$(mktemp -d "$PWD/reports/wayland-webview-parent.XXXXXXXX")
echo "$out"
source scripts/wayland-test-session.sh 1 800x560
dbus-run-session -- bash -euo pipefail -s -- "$out" "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" "$app_bin" <<'SESSION'
out=$1 outer=$2 app_bin=$3
unset DISPLAY WAYLAND_SOCKET SESSION_MANAGER
export XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config"
export WAYLAND_DISPLAY=plico-parent
mkdir -p "$XDG_CONFIG_HOME"
printf '[Windows]\nPlacement=Centered\n' >"$XDG_CONFIG_HOME/kwinrc"
kwin_wayland --no-lockscreen --wayland-display "$outer" --width 800 --height 560 --socket "$WAYLAND_DISPLAY" >"$out/kwin.log" 2>&1 &
wm=$!
trap 'kill ${app:-} "$wm" 2>/dev/null || true; wait || true; rm -rf "$XDG_RUNTIME_DIR"' EXIT
for _ in {1..100}; do [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]] && break; sleep .05; done
[[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]
WAYLAND_DEBUG=client "$app_bin" >"$out/app.log" 2>&1 &
app=$!
wait_log() {
    for _ in {1..160}; do
        grep -Eq "$1" "$out/app.log" && return
        kill -0 "$app" 2>/dev/null || break
        sleep .05
    done
    echo "Missing $1" >&2
    return 1
}
wait_log 'zxdg_exported_v2.*\.handle\('
wait_log 'set_destination\(640, 460\)'
# The first configure precedes mapping. KWin can swallow the first click if
# the parent has no seat focus yet, even with the correct viewport size.
wait_log 'wl_keyboard#.*[.]enter[(]'
fakeland ctl wait settled
fakeland ctl move --window focused 400 280
sleep .5
# Navigate from Page state to the offscreen Rename page button.
fakeland ctl click --window focused 320 242
for _ in {1..4}; do fakeland ctl key Tab; done
fakeland ctl key Return
wait_log 'zxdg_imported_v2.*set_parent_of'
fakeland ctl key Escape
sleep .5
# Keyboard navigation scrolled the page, revealing the file input.
fakeland ctl click --window focused 180 395
wait_log 'set_title\("Select files"\)'
for _ in {1..100}; do
    [[ $(grep -c 'zxdg_imported_v2.*set_parent_of' "$out/app.log") -ge 2 ]] && break
    sleep .05
done
[[ $(grep -c 'zxdg_imported_v2.*set_parent_of' "$out/app.log") == 2 ]]
handle=$(sed -n 's/.*zxdg_exported_v2.*\.handle("\([^"]*\)").*/\1/p' "$out/app.log" | head -1)
[[ -n "$handle" ]]
[[ $(grep -F .import_toplevel "$out/app.log" | grep -Fc "$handle") == 2 ]]
fakeland ctl key Escape
SESSION
