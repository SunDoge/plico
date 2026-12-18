#!/usr/bin/env bash
# WebKitGTK 4.1, a private Wayland compositor and English OCR. Never use XWayland.
set -euo pipefail
for tool in fakeland dbus-run-session tesseract; do command -v "$tool" >/dev/null; done
cargo build --locked --profile ci --example web_view --features linux-webview
bin=$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/web_view")
mkdir -p reports
cd "$(mktemp -d reports/wayland-web.XXXXXXXX)"
echo "Captures: $PWD"
unset WAYLAND_SOCKET DISPLAY
export WAYLAND_DISPLAY=plico-web-$$ GDK_BACKEND=wayland
export FAKELAND_SOCKET="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY.sock"
export XDG_CONFIG_HOME="$PWD/config"
export XDG_DATA_HOME="$PWD/data" XDG_CACHE_HOME="$PWD/cache" XDG_STATE_HOME="$PWD/state"
mkdir -p "$XDG_CONFIG_HOME"
fakeland serve --config /dev/stdin --window-policy floating:640x460 --output 1920x1080@120 \
    --scale "${1:-1}" --no-a11y --socket "$FAKELAND_SOCKET" \
    --socket-name "$WAYLAND_DISPLAY" <<<'{"input":{"touch":true}}' >server.log 2>&1 &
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
timeout 45 dbus-run-session -- "$bin" >app.log 2>&1 &
app=$!
expect_text() {
    local name=$1 pattern=$2 window=${3:-focused}
    local region=() psm=6
    if [[ $# -ge 4 ]]; then
        region=(--region "$4")
        psm=7
    fi
    for _ in {1..24}; do
        sleep .15
        kill -0 "$app" || break
        fakeland ctl shot --window "$window" "${region[@]}" "$name.png" 2>/dev/null || continue
        tesseract "$name.png" stdout --psm "$psm" -l eng >"$name.txt" 2>/dev/null
        if grep -Eiq "$pattern" "$name.txt"; then return 0; fi
    done
    tail -20 app.log >&2
    echo "Missing '$pattern' in $name.png" >&2
    return 1
}
expect_text first 'Browser inside'
if [[ ${2:-} == pinch ]]; then
    # The responsive page reports page zoom independently from OS scale.
    pinch_start() {
        local scale=$1 y=${2:-175}
        fakeland ctl raw inject "$(printf '{"primitives":[
            {"type":"pointer_motion","pos":{"type":"window","x":420,"y":%s}},
            {"type":"pointer_frame"},
            {"type":"pinch_begin","fingers":2},
            {"type":"pinch_update","dx":-2,"dy":1,"scale":%s,"rotation":0}
        ]}' "$y" "$scale")" >/dev/null
    }
    pinch_finish() {
        fakeland ctl raw inject "$(printf '{"primitives":[{"type":"pinch_end","cancelled":%s}]}' "$1")" >/dev/null
    }
    pinch_start 1.5 65
    pinch_finish false
    expect_text pinch_outside 'Normal width'
    pinch_start 1.5
    expect_text pinch_live 'Page zoomed'
    pinch_finish true
    expect_text pinch_cancelled 'Normal width'
    pinch_start 1.5
    pinch_finish false
    expect_text pinch_committed 'Page zoomed'
    fakeland ctl click --window focused 50 66
    expect_text pinch_hidden 'Show page'
    fakeland ctl click --window focused 50 66
    expect_text pinch_shown 'Page zoomed'
    pinch_start 0.667
    pinch_finish false
    expect_text pinch_reset 'Normal width'
    fakeland ctl window close
    wait "$app"
    unset app
    exit
fi
fakeland ctl raw inject '{"primitives":[
    {"type":"touch_down","id":3,"pos":{"type":"window","x":462,"y":220}},
    {"type":"touch_down","id":5,"pos":{"type":"window","x":490,"y":220}},
    {"type":"touch_frame"}
]}' >/dev/null
expect_text two_touches 'Two contacts'
fakeland ctl raw inject '{"primitives":[
    {"type":"touch_motion","id":5,"pos":{"type":"window","x":635,"y":220}},
    {"type":"touch_up","id":3},
    {"type":"touch_frame"}
]}' >/dev/null
expect_text one_touch 'Outside move'
fakeland ctl raw inject '{"primitives":[{"type":"touch_up","id":5},{"type":"touch_frame"}]}' >/dev/null
expect_text touch_end 'No contacts'
fakeland ctl click --window focused 250 215
fakeland ctl type hello
expect_text typed 'hello' focused '134,201,57,24'
fakeland ctl key Tab
fakeland ctl key space
expect_text tab '^1$' focused '54,250,15,23'
fakeland ctl raw inject '{"primitives":[
    {"type":"touch_down","id":3,"pos":{"type":"window","x":61,"y":263}},
    {"type":"touch_frame"},
    {"type":"touch_up","id":3},
    {"type":"touch_frame"}
]}' >/dev/null
expect_text clicked '^2$' focused '54,250,15,23'
fakeland ctl raw inject '{"primitives":[
    {"type":"touch_down","id":3,"pos":{"type":"window","x":462,"y":220}},
    {"type":"touch_frame"}
]}' >/dev/null
expect_text active_touch 'One contact'
fakeland ctl click --window focused 50 66
expect_text hidden 'Show page'
if grep -qi 'Page state' hidden.txt; then exit 1; fi
fakeland ctl click --window focused 50 66
expect_text shown 'Page state hello'
grep -Eiq '2[.]? +clicks' shown.txt
expect_text cancelled_touch 'Contact cancelled'
fakeland ctl raw inject '{"primitives":[{"type":"touch_up","id":3},{"type":"touch_frame"}]}' >/dev/null
fakeland ctl scroll --window focused 190 365 95
expect_text scroll 'last row'
fakeland ctl window resize 725x500
expect_text resized 'Notes'
grep -qi 'Page state hello' resized.txt
fakeland ctl click --window focused 190 430
fakeland ctl key Tab
fakeland ctl key Return
expect_text prompt 'Name this page'
fakeland ctl key Escape
expect_text cancelled 'Name unchanged'
fakeland ctl window focus --window 'title:^Plico Web View$'
fakeland ctl click --window focused 180 324
fakeland ctl key Tab
fakeland ctl key Return
expect_text prompt_again 'Name this page'
fakeland ctl type Published
fakeland ctl key Return
expect_text accepted 'Published' 'title:^Plico Web View$'
printf 'File contents delivered\n' >payload.txt
open_file_chooser() {
    fakeland ctl window focus --window 'title:^Plico Web View$'
    fakeland ctl click --window focused 180 324
    fakeland ctl key Tab
    fakeland ctl key Tab
    fakeland ctl key space
    fakeland ctl wait window 'title:^Select files$' --timeout 8s
}
open_file_chooser
fakeland ctl key Escape
expect_text returned 'Attach text' 'title:^Plico Web View$'
open_file_chooser
fakeland ctl key ctrl+l
fakeland ctl type "$PWD/payload.txt"
expect_text entered_path 'payload[.]txt' 'title:^Select files$'
fakeland ctl key Return
expect_text selected 'File contents delivered' 'title:^Plico Web View$'
open_file_chooser
fakeland ctl window close --window 'title:^Plico Web View$'
wait "$app"
unset app
