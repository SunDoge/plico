#!/usr/bin/env bash
set -euo pipefail
source scripts/wayland-test-session.sh 1.75

log=$(mktemp)
trap 'rm -f -- "$log"; kill "$server" 2>/dev/null || true; wait "$server" || true' EXIT
XDG_ACTIVATION_TOKEN=plico-test-launch WAYLAND_DEBUG=client \
    timeout 120 mise run test:rust -- -p plico-shell --test native_windows -- --ignored --nocapture --test-threads=1 --skip accessibility_window_title_probe >"$log" 2>&1 ||
    { grep -n -C 4 'panicked at' "$log" >&2 || true; tail -60 "$log" >&2; exit 1; }
for token in plico-test-launch plico-test-restore; do
    [[ $(grep -Fc ".activate(\"$token\", wl_surface" "$log") == 1 ]] ||
        { echo "Expected exactly one activation for $token" >&2; exit 1; }
done
awk '
    match($0, /xdg_toplevel#[0-9]+\./) {
        window = substr($0, RSTART, RLENGTH)
        request = substr($0, RSTART + RLENGTH)
        if (request ~ /^set_title\("primary"\)/) primary = window
        if (window == primary && request ~ /^(set|unset)_(maximized|fullscreen)\(/) {
            sub(/\(.*/, "", request)
            modes = modes " " request
        }
    }
    END { exit modes != " set_maximized unset_maximized set_fullscreen unset_fullscreen" }
' "$log" || { echo "Expected rapid Wayland toggles to emit opposite requests" >&2; exit 1; }
grep -Eq 'xdg_activation_v1#[0-9]+\.get_activation_token\(' "$log" &&
    grep -Eq 'xdg_activation_token_v1#[0-9]+\.destroy\(' "$log" ||
    { echo "Expected a compositor activation request and cleanup for the tokenless restore" >&2; exit 1; }
awk '
    match($0, /xdg_toplevel#[0-9]+\.set_title\(/) {
        object = substr($0, RSTART, RLENGTH)
        if ($0 ~ /\.set_title\("renamed while hidden"\)/) renamed = object
        if (renamed == object && $0 ~ /\.set_title\("secondary"\)/) restored = 1
    }
    END { exit !(renamed && restored) }
' "$log" || { echo "Expected the remounted window to apply a hidden title change and restore its initial title" >&2; exit 1; }
[[ $(grep -Fc '.set_margin(250, 0, 0, 470)' "$log") == 3 ]] ||
    { echo "Expected the layer overlay to retain its position across recreation" >&2; exit 1; }
grep -Eq '\.get_layer_surface\(.*,[[:space:]]1, "dev\.plico\.OverlayProbe"' "$log" &&
    grep -Eq 'zwlr_layer_surface_v1#[0-9]+\.set_layer\(1\)' "$log" &&
    grep -Eq 'zwlr_layer_surface_v1#[0-9]+\.set_layer\(3\)' "$log" ||
    { echo "Expected the overlay to restore its bottom layer and switch layers in place" >&2; exit 1; }
awk -F '[ .(),]+' '
    { last = NF - ($NF == "") }
    /\.get_xdg_surface\(/ { surface[$(last-1)] = $last; delete title[$last] }
    /\.get_toplevel\(/ { toplevel[$last] = surface[$(last-4)] }
    /\.set_title\("(primary|secondary)"\)/ { title[toplevel[$(last-2)]] = $last }
    /\.set_opaque_region\(/ {
        target = title[$(last-2)]
        if (target == "\"primary\"") {
            if ($last == "nil") rounded = 1
            else bad_rounded = 1
        }
        if (target == "\"secondary\"" && $last ~ /^wl_region#/) opaque++
    }
    END { exit !(rounded && !bad_rounded && opaque >= 2) }
' "$log" || { echo "Expected only the opaque window to advertise an opaque region after recreation" >&2; exit 1; }
awk '
    /\.set_title\("menu owner"\)/ { probe = 1 }
    !probe && /xdg_popup.*\.grab\(/ { keyboard_grab = 1 }
    probe && /xdg_positioner.*\.set_reactive\(/ { reactive = 1 }
    probe && /xdg_positioner.*\.set_anchor_rect\([1-9][0-9]{0,3}, [0-9]+, 1, 1\)/ { anchor = 1 }
    probe && /\.get_popup\(/ { opened = 1 }
    probe && /xdg_popup.*\.destroy\(/ { closed = 1 }
    probe && /xdg_popup.*\.(grab|popup_done)\(/ { implicit_close = 1 }
    END { exit !(keyboard_grab && reactive && anchor && opened && closed && !implicit_close) }
' "$log" || { echo "Expected a keyboard grab and a separate reactive popup without a grab" >&2; exit 1; }
grep 'test result:' "$log"
