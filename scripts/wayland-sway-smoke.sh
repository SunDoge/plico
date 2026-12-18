#!/usr/bin/env bash
# Exercise native windows, input and scale changes on a nested Sway desktop.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-desktop}
case "$mode" in
    desktop|outputs) ;;
    ime) command -v fcitx5 >/dev/null; command -v fcitx5-remote >/dev/null ;;
    *) echo "Usage: $0 [desktop|ime|outputs]" >&2; exit 2 ;;
esac
for command in sway swaymsg fakeland jq tesseract dbus-run-session; do command -v "$command" >/dev/null; done
cargo build --locked --profile ci -p plico-window-wayland --example wayland-counter
bin=$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/wayland-counter")

mkdir -p reports
out=$(mktemp -d "$PWD/reports/wayland-sway.XXXXXXXX")
echo "Captures: $out"
source scripts/wayland-test-session.sh 1 960x720
export out bin mode outer="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
source scripts/wayland-test-bus.sh
wayland_test_bus private-home <<'SESSION'
runtime=$XDG_RUNTIME_DIR

cleanup() {
    if [[ -n ${im:-} ]]; then
        kill "$im" 2>/dev/null || true
        wait "$im" 2>/dev/null || true
    fi
    kill ${app:-} ${wm:-} 2>/dev/null || true
    wait ${app:-} ${wm:-} 2>/dev/null || true
}
trap cleanup EXIT

cat >"$out/sway.config" <<'CONFIG'
xwayland disable
default_border none
default_floating_border none
for_window [title="^Plico Wayland$"] floating enable, border none, move position center
CONFIG
unset DISPLAY SWAYSOCK I3SOCK WAYLAND_SOCKET
export XDG_CURRENT_DESKTOP=sway XDG_SESSION_TYPE=wayland
outputs=1
if [[ $mode == outputs ]]; then outputs=2; fi
WAYLAND_DISPLAY="$outer" WLR_BACKENDS=wayland WLR_RENDERER=gles2 WLR_WL_OUTPUTS="$outputs" \
    sway --config "$out/sway.config" >"$out/sway.log" 2>&1 &
wm=$!
shopt -s nullglob
for _ in {1..100}; do
    wayland=("$runtime"/wayland-*)
    ipc=("$runtime"/sway-ipc.*.sock)
    if [[ ${#ipc[@]} == 1 && ${#wayland[@]} -ge 1 && -S ${wayland[0]} ]]; then
        break
    fi
    kill -0 "$wm" || { cat "$out/sway.log" >&2; exit 1; }
    sleep .05
done
[[ ${#ipc[@]} == 1 && -S ${wayland[0]:-} ]] || { cat "$out/sway.log" >&2; exit 1; }
export WAYLAND_DISPLAY="${wayland[0]}" SWAYSOCK="${ipc[0]}"

command_sway() {
    swaymsg -r "$1" | jq -e 'all(.[]; .success == true)' >/dev/null
}

WAYLAND_DEBUG=client timeout 30 "$bin" >"$out/app.log" 2>&1 &
app=$!
wait_log() {
    local pattern=$1 from=${2:-1}
    for _ in {1..100}; do
        if tail -n "+$from" "$out/app.log" | grep -E "$pattern" >/dev/null; then return; fi
        kill -0 "$app" || break
        sleep .05
    done
    echo "Missing $pattern in $out/app.log" >&2
    tail -30 "$out/app.log" >&2
    return 1
}
wait_log 'wp_viewport#[0-9]+\.set_destination\(560, 380\)'
if [[ $mode == outputs ]]; then
    swaymsg -r -t get_outputs >"$out/outputs-before.json"
    mapfile -t active < <(jq -r 'map(select(.active)) | sort_by(.rect.x) | .[].name' "$out/outputs-before.json")
    [[ ${#active[@]} == 2 ]]
    normal=${active[0]} dense=${active[1]}
    workspace=$(jq -er --arg dense "$dense" '.[] | select(.name == $dense) | .current_workspace' "$out/outputs-before.json")
    command_sway "output $normal scale 1"
    command_sway "output $dense scale 1.5"
    start=$(wc -l <"$out/app.log")
    command_sway "[title=\"^Plico Wayland$\"] move container to output $dense"
    wait_log '\.set_source\(0\.0+, 0\.0+, 840\.0+, 570\.0+\)' "$((start+1))"

    start=$(wc -l <"$out/app.log")
    command_sway "output $dense disable"
    swaymsg -r -t get_outputs >"$out/outputs-after.json"
    swaymsg -r -t get_tree >"$out/tree-after.json"
    jq -e --arg normal "$normal" '[.[] | select(.active) | .name] == [$normal]' "$out/outputs-after.json" >/dev/null
    wait_log 'wl_registry#[0-9]+\.global_remove\(' "$((start+1))"
    jq -e --arg normal "$normal" '
        .nodes[] | select(.name == $normal) |
        any(.. | objects; .name == "Plico Wayland" and .type == "floating_con")
    ' "$out/tree-after.json" >/dev/null
    # Sway moves the workspace to the remaining output but can keep another
    # workspace visible there. Reveal the migrated window before checking its buffer.
    command_sway "workspace $workspace"
    wait_log '\.preferred_scale\(120\)' "$((start+1))"
    wait_log '\.set_source\(0\.0+, 0\.0+, 560\.0+, 380\.0+\)' "$((start+1))"

    command_sway "output $dense enable"
    start=$(wc -l <"$out/app.log")
    command_sway "[title=\"^Plico Wayland$\"] move container to output $dense"
    wait_log '\.set_source\(0\.0+, 0\.0+, 840\.0+, 570\.0+\)' "$((start+1))"
    command_sway '[title="^Plico Wayland$"] kill'
    wait "$app"
    unset app
    exit 0
fi
command_sway '[title="^Plico Wayland$"] focus'
for key in Tab Return Tab space Tab; do
    fakeland ctl key "$key"
done
fakeland ctl type hello
fakeland ctl key BackSpace
fakeland ctl wait settled
fakeland ctl shot "$out/after-input.png"
tesseract "$out/after-input.png" stdout --psm 11 >"$out/after-input.txt" 2>/dev/null
grep -Fx 'Count: 1' "$out/after-input.txt"
grep -Fx 'hell' "$out/after-input.txt"

if [[ $mode == ime ]]; then
    fakeland ctl key ctrl+a
    fakeland ctl key BackSpace
    source scripts/wayland-test-ime.sh
    wayland_test_pinyin_profile
    fcitx5 >"$out/fcitx5.log" 2>&1 &
    im=$!
    wait_log 'zwp_text_input_v3#[0-9]+\.enable\('
    fcitx5-remote -s pinyin
    [[ $(fcitx5-remote -n) == pinyin ]]
    for key in n i h a o; do fakeland ctl key "$key"; done
    wait_log 'preedit_string\("ni hao",'
    fakeland ctl shot "$out/candidates.png"
    fakeland ctl key space
    wait_log 'commit_string\("你好"\)'
    wait_log 'set_surrounding_text\("你好", 6, 6\)'
    fakeland ctl shot "$out/committed.png"
fi

start=$(wc -l <"$out/app.log")
command_sway '[title="^Plico Wayland$"] resize set width 520 px height 340 px'
wait_log '\.set_destination\(520, 340\)' "$((start+1))"
start=$(wc -l <"$out/app.log")
command_sway 'output * scale 1.5'
wait_log '\.preferred_scale\(180\)' "$((start+1))"
wait_log '\.set_source\(0\.0+, 0\.0+, 780\.0+, 510\.0+\)' "$((start+1))"
fakeland ctl shot "$out/fractional-scale.png"

start=$(wc -l <"$out/app.log")
command_sway '[title="^Plico Wayland$"] fullscreen enable'
swaymsg -r -t get_tree | jq -e 'any(.. | objects; .name == "Plico Wayland" and .fullscreen_mode == 1)' >/dev/null
extent=$(swaymsg -r -t get_outputs | jq -er 'first(.[] | select(.active) | .rect | [.width, .height]) | join(", ")')
wait_log "\.set_destination\($extent\)" "$((start+1))"
start=$(wc -l <"$out/app.log")
command_sway '[title="^Plico Wayland$"] fullscreen disable'
wait_log '\.set_destination\(520, 340\)' "$((start+1))"
command_sway '[title="^Plico Wayland$"] kill'
wait "$app"
unset app
SESSION
