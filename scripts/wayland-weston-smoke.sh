#!/usr/bin/env bash
# Exercise native windows and presentation feedback on the Weston desktop shell.
set -euo pipefail
cd "$(dirname "$0")/.."
weston=${WESTON_TEST_BIN:-weston}
command -v "$weston" >/dev/null
mode=${1:-presentation}
case "$mode" in
    presentation)
        cargo build --locked --profile ci --example counter --features plico-desktop/profiling
        example=counter
        size='640, 480'
        ;;
    ime)
        cargo build --locked --profile ci -p plico-window-wayland --example wayland-counter
        example=wayland-counter
        size='560, 380'
        field_word=Type focus_offset=25 crop_offset=-13
        ;;
    ime-web)
        cargo build --locked --profile ci --example web_view --features linux-webview
        example=web_view
        size='640, 460'
        field_word=state focus_offset=65 crop_offset=35
        ;;
    idle) command -v dbus-run-session >/dev/null ;;
    *) echo "Usage: $0 [presentation|ime|ime-web|idle]" >&2; exit 2 ;;
esac
mkdir -p reports
out=$(mktemp -d "$PWD/reports/wayland-weston.XXXXXXXX")
echo "Captures: $out"
source scripts/wayland-test-session.sh 1 960x720

nested="plico-weston-$$"
{
    printf '[shell]\npanel-position=none\nbackground-color=0xff12202e\n'
    if [[ -n ${WESTON_TEST_SHELL_CLIENT:-} ]]; then
        printf 'client=%s\n' "$WESTON_TEST_SHELL_CLIENT"
    fi
    if [[ -n ${WESTON_TEST_INPUT_METHOD:-} ]]; then
        printf '\n[input-method]\npath=%s\n' "$WESTON_TEST_INPUT_METHOD"
    fi
} >"$out/weston.ini"
(
    ulimit -c 0
    exec "$weston" --backend=wayland --renderer=gl --width=960 --height=720 \
        --display="$WAYLAND_DISPLAY" --socket="$nested" --config="$out/weston.ini" \
        --log="$out/weston.log"
) &
wm=$!
cleanup() {
    if [[ -n ${app:-} ]]; then kill "$app" 2>/dev/null || true; wait "$app" || true; fi
    kill "$wm" 2>/dev/null || true
    wait "$wm" || true
    kill "$server" 2>/dev/null || true
    wait "$server" || true
}
trap cleanup EXIT
for _ in {1..100}; do
    [[ -S "$XDG_RUNTIME_DIR/$nested" ]] && break
    kill -0 "$wm"
    sleep .05
done
[[ -S "$XDG_RUNTIME_DIR/$nested" ]]
export WAYLAND_DISPLAY="$nested"
unset DISPLAY
if [[ $mode == idle ]]; then
    WAYLAND_DEBUG=client timeout 45 dbus-run-session -- mise run test:rust -- -p plico-shell --lib \
        weston_window_uses_the_idle_portal_across_pause_hide_and_restore -- --ignored --nocapture \
        >"$out/app.log" 2>&1 || { tail -80 "$out/app.log" >&2; exit 1; }
    ! grep -Fq '"zwp_idle_inhibit_manager_v1"' "$out/app.log"
    grep 'test result:' "$out/app.log"
    exit 0
fi
bin=${CARGO_TARGET_DIR:-target}/ci/examples/$example
PLICO_FRAME_FILE="$out/frames.jsonl" WAYLAND_DEBUG=client "$bin" >"$out/app.log" 2>&1 &
app=$!

window='title:Weston Compositor'
wait_log() {
    for _ in {1..100}; do
        grep -Eq "$1" "$out/app.log" && return
        kill -0 "$app"
        sleep .05
    done
    echo "Missing $1 in $out/app.log" >&2
    return 1
}
wait_log "wp_viewport#[0-9]+\.set_destination\($size\)"

if [[ "$mode" == ime || "$mode" == ime-web ]]; then
    command -v magick >/dev/null
    first=
    for _ in {1..15}; do
        fakeland ctl shot --window "$window" "$out/ime-before.png" >&2
        first=$(tesseract "$out/ime-before.png" stdout --psm 11 tsv 2>/dev/null |
            awk -F '\t' -v word="$field_word" '$1 == 5 && $12 == word && !found++ { print $7, $8 }')
        [[ -n "$first" ]] && break
        sleep .05
    done
    [[ -n "$first" ]]
    read -r x y <<<"$first"
    fakeland ctl move --window "$window" "$((x+focus_offset))" "$((y+4))"
    for _ in {1..4}; do
        sleep .2
        fakeland ctl click --window "$window" "$((x+focus_offset))" "$((y+4))"
        grep -Eq 'zwp_text_input_v1#[0-9]+\.enter\(' "$out/app.log" && break
    done
    wait_log 'zwp_text_input_v1#[0-9]+\.enter\('
    sleep .2
    # Coordinates of the first key and the space bar on Weston's virtual keyboard.
    fakeland ctl click --window "$window" 156 603
    wait_log 'zwp_text_input_v1#[0-9]+\.preedit_string\([0-9]+, "q", "q"\)'
    fakeland ctl wait settled
    fakeland ctl shot --window "$window" "$out/ime-preedit.png"
    fakeland ctl click --window "$window" 787 734
    wait_log 'zwp_text_input_v1#[0-9]+\.preedit_styling\(0, 1, 1\)'
    if [[ "$mode" == ime-web ]]; then
        for _ in {2..7}; do
            fakeland ctl click --window "$window" 787 734
        done
        wait_log 'zwp_text_input_v1#[0-9]+\.preedit_styling\(0, 1, 7\)'
        fakeland ctl wait settled
        fakeland ctl shot --window "$window" "$out/ime-styled.png"
        red=$(magick "$out/ime-styled.png" -crop "85x45+$((x+crop_offset))+$((y-17))" \
            -fx 'r > g + 0.25 && r > b + 0.25' -format '%[fx:maxima]' info:)
        [[ "$red" == 1 ]]
    else
        fakeland ctl click --window "$window" 787 734
        wait_log 'zwp_text_input_v1#[0-9]+\.preedit_styling\(0, 1, 2\)'
        fakeland ctl wait settled
        fakeland ctl shot --window "$window" "$out/ime-styled.png"
        difference=$(magick "$out/ime-preedit.png" "$out/ime-styled.png" \
            -crop "85x45+$((x+crop_offset))+$((y-17))" +repage -compose difference -composite \
            -format '%[fx:maxima]' info:)
        awk -v difference="$difference" 'BEGIN { exit !(difference > 0.25) }'
    fi
    fakeland ctl click --window "$window" 335 736
    wait_log 'zwp_text_input_v1#[0-9]+\.commit_string\([0-9]+, "q "\)'
    wait_log 'zwp_text_input_v1#[0-9]+\.set_surrounding_text\("q ", 2, 2\)'
    if [[ "$mode" == ime-web ]]; then
        fakeland ctl wait settled
        fakeland ctl shot --window "$window" "$out/ime-committed.png"
        exit 0
    fi
    fakeland ctl shot --window "$window" "$out/ime-committed.png"
    fakeland ctl click --window "$window" 788 588
    wait_log 'zwp_text_input_v1#[0-9]+\.delete_surrounding_text\((-1|1), 1\)'
    wait_log 'zwp_text_input_v1#[0-9]+\.set_surrounding_text\("q", 1, 1\)'
    fakeland ctl shot --window "$window" "$out/ime-deleted.png"
    fakeland ctl click --window "$window" 576 734
    wait_log 'zwp_text_input_v1#[0-9]+\.keysym\([0-9]+, [0-9]+, 65361, 1, [0-9]+\)'
    wait_log 'zwp_text_input_v1#[0-9]+\.set_surrounding_text\("q", 0, 0\)'
    fakeland ctl click --window "$window" 156 634
    wait_log 'zwp_text_input_v1#[0-9]+\.deactivate\('
    fakeland ctl shot --window "$window" "$out/ime-navigated.png"
    exit 0
fi

counter_position() {
    fakeland ctl shot --window "$window" "$1" >&2
    tesseract "$1" stdout --psm 11 tsv 2>/dev/null |
        awk -F '\t' '$1 == 5 && $12 ~ /^[0-9]$/ && !found++ { print $7, $8, $12 }'
}
first=
for _ in {1..15}; do
    first=$(counter_position "$out/initial.png")
    [[ -n "$first" ]] && break
    sleep .05
done
read -r x y count <<<"$first"
[[ "$count" == 0 ]]
for _ in {1..4}; do
    fakeland ctl click --window "$window" "$((x+52))" "$((y+67))"
    sleep .18
done
read -r _ _ count < <(counter_position "$out/updated.png")
(( count > 0 ))
for _ in {1..60}; do
    jq -es 'any(.[]; .kind == "display" and .displayed_ns != null and .refresh_ns > 0)' \
        "$out/frames.jsonl" >/dev/null && break
    sleep .05
done
jq -es 'any(.[]; .kind == "display" and .displayed_ns != null and .refresh_ns > 0)' "$out/frames.jsonl"

# The counter uses the client-side title bar on Weston.
fakeland ctl click --window "$window" "$((x+579))" "$((y-107))"
for _ in {1..80}; do
    kill -0 "$app" 2>/dev/null || break
    sleep .05
done
! kill -0 "$app" 2>/dev/null
wait "$app"
unset app
