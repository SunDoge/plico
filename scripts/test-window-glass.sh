#!/usr/bin/env bash
# Run from a Wayland desktop. All captures and effect changes target an isolated KWin.
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C.UTF-8
capture=spectacle
if [[ ${1:-} == --fakeland ]]; then
    capture=fakeland
    source scripts/wayland-test-session.sh 1 800x560
fi
for tool in dbus-run-session kwin_wayland qdbus6 magick python3 "$capture"; do
    command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
python3 -c 'import gi; gi.require_version("Gtk", "4.0")'
cargo build --locked --profile ci --example window_glass
outer=${WAYLAND_DISPLAY:?Run inside a Wayland session}
[[ $outer == /* ]] || outer="$XDG_RUNTIME_DIR/$outer"
mkdir -p reports/window-glass
out=$(mktemp -d "$PWD/reports/window-glass/run.XXXXXXXX")
echo "Captures: $out"
magick -size 12x12 xc:'#ffe2c9' -fill '#275ca4' -draw 'rectangle 0,0 5,5 rectangle 6,6 11,11' "$out/tile.png"
magick -size 800x560 "tile:$out/tile.png" "$out/checker.png"

dbus-run-session -- bash -s -- "$outer" "$out" "$capture" <<'SESSION'
set -euo pipefail
out=$2
unset DISPLAY WAYLAND_DISPLAY WAYLAND_SOCKET SESSION_MANAGER
runtime=$(mktemp -d)
export XDG_RUNTIME_DIR="$runtime" XDG_CURRENT_DESKTOP=KDE
export XDG_CONFIG_HOME="$runtime/config" XDG_CACHE_HOME="$runtime/cache" XDG_DATA_HOME="$runtime/data"
mkdir -p "$XDG_CONFIG_HOME"
printf '[Plugins]\nblurEnabled=true\n[Windows]\nPlacement=Centered\n' > "$XDG_CONFIG_HOME/kwinrc"
# Only the disposable compositor on our private display runs without a locker.
kwin_wayland --no-lockscreen --wayland-display "$1" --width 800 --height 560 --socket plico-test >"$out/kwin.log" 2>&1 &
kwin=$!
cleanup() {
    kill ${demo:-} ${pattern:-} "$kwin" 2>/dev/null || true
    wait || true
    rm -rf -- "$runtime"
}
trap cleanup EXIT
export WAYLAND_DISPLAY=plico-test QT_QPA_PLATFORM=wayland
for i in {1..100}; do
    [[ -S "$runtime/$WAYLAND_DISPLAY" ]] && break
    sleep 0.1
done
[[ -S "$runtime/$WAYLAND_DISPLAY" ]]
sleep 1
owner=$(qdbus6 org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.GetConnectionUnixProcessID org.kde.KWin)
[[ "$owner" == "$kwin" ]] || { echo "Refusing to use a different compositor" >&2; exit 1; }
# A separate, software-rendered window keeps the backdrop independent of Plico.
GDK_BACKEND=wayland GSK_RENDERER=cairo python3 - "$out/checker.png" >"$out/pattern.log" 2>&1 <<'CHECKER' &
import sys
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk

def show_pattern(app):
    window = Gtk.ApplicationWindow(application=app, decorated=False)
    window.set_child(Gtk.Picture.new_for_filename(sys.argv[1]))
    window.fullscreen()
    window.present()

app = Gtk.Application()
app.connect("activate", show_pattern)
sys.exit(app.run([]))
CHECKER
pattern=$!
sleep 1
"${CARGO_TARGET_DIR:-target}/ci/examples/window_glass" >"$out/window.log" 2>&1 &
demo=$!
sleep 4
kill -0 "$pattern" "$demo"
shot(){
    if [[ $1 == fakeland ]]; then
        fakeland ctl shot --window any "$2"
    else
        spectacle -b -n -f -o "$2"
    fi
    # Spectacle may exit successfully even if the capture failed.
    [[ -s "$2" ]]
}
shot "$3" "$out/blur.png"
qdbus6 org.kde.KWin /Effects org.kde.kwin.Effects.unloadEffect blur
sleep 1
shot "$3" "$out/clear.png"
SESSION

# Sample the translucent strip above the WGSL pane, away from the titlebar.
contrast() {
    magick "$1" -crop 408x36+192+154 -colorspace Gray -format '%[fx:standard_deviation]' info:
}
blur=$(contrast "$out/blur.png")
clear=$(contrast "$out/clear.png")
echo "Background luminance standard deviation with blur $blur, without blur $clear"
awk -v a="$blur" -v b="$clear" 'BEGIN { exit !(b > 0.05 && a < b / 4) }'
