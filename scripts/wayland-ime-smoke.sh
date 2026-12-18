#!/usr/bin/env bash
# Pinyin via KWin's actual input method socket, on a disposable display and bus.
set -euo pipefail
cd "$(dirname "$0")/.."
for tool in fakeland kwin_wayland fcitx5 fcitx5-remote dbus-run-session; do
    command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
case ${1:-counter} in
    counter)
        cargo build --locked --release -p plico-window-wayland --example wayland-counter
        app_bin=$(realpath "${CARGO_TARGET_DIR:-target}/release/examples/wayland-counter")
        size="560, 380" x=240 y=313
        ;;
    web)
        cargo build --locked --profile ci --example web_view --features linux-webview
        app_bin=$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/web_view")
        size="640, 460" x=320 y=242
        ;;
    *) echo "Usage: $0 [counter|web]" >&2; exit 2 ;;
esac
mkdir -p reports
out=$(mktemp -d "$PWD/reports/wayland-ime.XXXXXXXX")
echo "Captures: $out"
source scripts/wayland-test-session.sh 1 800x560
dbus-run-session -- bash -eus -- "$out" "$app_bin" "$size" "$x" "$y" <<'IM'
out=$1 app_bin=$2 size=$3 x=$4 y=$5
outer="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
unset DISPLAY SESSION_MANAGER WAYLAND_DISPLAY
export XDG_CURRENT_DESKTOP=KDE
export XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_CONFIG_HOME=$(mktemp -d)
export XDG_DATA_HOME="$XDG_CONFIG_HOME/data" XDG_CACHE_HOME="$XDG_CONFIG_HOME/cache"
source scripts/wayland-test-ime.sh
wayland_test_pinyin_profile
printf '[Windows]\nPlacement=Centered\n[Wayland]\nVirtualKeyboardEnabled=true\n' >"$XDG_CONFIG_HOME/kwinrc"
kwin_wayland --no-lockscreen --wayland-display "$outer" --width 800 --height 560 --socket plico-ime --inputmethod "$(command -v fcitx5)" >"$out/kwin.log" 2>&1 &
im=$!
trap 'kill "$im" ${app:-} 2>/dev/null || true; wait || true; rm -rf -- "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR"' EXIT
export WAYLAND_DISPLAY=plico-ime
for _ in {1..100}; do
    [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]] && break
    sleep .05
done
[[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]
WAYLAND_DEBUG=client "$app_bin" >"$out/app.log" 2>&1 &
app=$!
wait_for() {
    for _ in {1..100}; do
        grep -Fq "$1" "$out/app.log" && return
        sleep .05
    done
    echo "Missing Wayland event: $1" >&2
    exit 1
}
wait_for "set_destination($size)"
fakeland ctl wait settled
fakeland ctl move --window focused 400 280
sleep .15
fakeland ctl move --window focused "$x" "$y"
sleep .15
fakeland ctl click --window focused "$x" "$y"
wait_for '.enable()'
fcitx5-remote -s pinyin
[[ $(fcitx5-remote -n) == pinyin ]]
for k in n i h a o; do
    fakeland ctl key "$k"
    sleep .05
done
wait_for 'preedit_string("ni hao",'
sleep .3
fakeland ctl shot --window focused "$out/candidates.png"
fakeland ctl key space
wait_for 'commit_string("你好")'
wait_for 'set_surrounding_text("你好", 6, 6)'
sleep .3
fakeland ctl shot --window focused "$out/committed.png"
if [[ $app_bin == */web_view ]]; then
    fakeland ctl key Tab
    wait_for '.disable()'
fi
kill "$app"
wait "$app" || true
unset app
IM
