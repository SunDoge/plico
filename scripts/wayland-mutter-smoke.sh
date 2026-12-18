#!/usr/bin/env bash
# Run the native counter or compare Vulkan presentation on isolated Mutter.
set -euo pipefail
cd "$(dirname "$0")/.."
export mutter=${MUTTER_TEST_BIN:-mutter}
export mode=${1:-desktop}
export headless=0
if [[ $mode == presentation-headless ]]; then
    mode=presentation
    headless=1
fi
case "$mode" in
    desktop) dependencies=(xdotool magick tesseract) ;;
    vulkan) dependencies=(vkcube) ;;
    presentation) dependencies=(vkcube jq) ;;
    *) echo "Usage: $0 [desktop|vulkan|presentation|presentation-headless]" >&2; exit 2 ;;
esac
if ((headless)); then
    dependencies+=(wayland-info)
else
    dependencies+=(xvfb-run)
fi
for command in "$mutter" dbus-run-session "${dependencies[@]}"; do
    command -v "$command" >/dev/null
done
if [[ $mode == desktop ]]; then
    cargo build --locked --profile ci -p plico-window-wayland --example wayland-counter
    export bin
    bin=$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/wayland-counter")
elif [[ $mode == presentation ]]; then
    export bin
    bin=$(cargo test --locked --profile ci -p plico-window-wayland --lib --no-run --message-format=json |
        jq -r 'select(.reason == "compiler-artifact" and .target.name == "plico_window_wayland" and .profile.test) | .executable')
    [[ -x "$bin" ]]
fi
mkdir -p reports
export out
out=$(mktemp -d "$PWD/reports/wayland-mutter.XXXXXXXX")
echo "Captures: $out"

source scripts/wayland-test-bus.sh
wayland_test_bus private-home <<'BUS'
runner=()
if ((!headless)); then runner=(xvfb-run -a -s '-screen 0 1280x900x24'); fi
"${runner[@]}" bash -euo pipefail <<'SESSION'
unset WAYLAND_DISPLAY WAYLAND_SOCKET
export GSETTINGS_BACKEND=memory XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME
plugin=()
if [[ -n ${MUTTER_TEST_PLUGIN:-} ]]; then plugin=(--mutter-plugin "$MUTTER_TEST_PLUGIN"); fi
cleanup() {
    kill ${app:-} ${wm:-} 2>/dev/null || true
    wait ${app:-} ${wm:-} 2>/dev/null || true
}
trap cleanup EXIT
backend=(--nested)
if ((headless)); then
    unset DISPLAY
    backend=(--headless --virtual-monitor 1280x900@120)
fi
"$mutter" --wayland "${backend[@]}" --no-x11 --wayland-display plico-mutter "${plugin[@]}" >"$out/mutter.log" 2>&1 &
wm=$!
for _ in {1..100}; do
    [[ -S "$XDG_RUNTIME_DIR/plico-mutter" ]] && break
    kill -0 "$wm" || { cat "$out/mutter.log" >&2; exit 1; }
    sleep .05
done
[[ -S "$XDG_RUNTIME_DIR/plico-mutter" ]]
if ((headless)); then
    WAYLAND_DISPLAY=plico-mutter wayland-info >"$out/protocols.log"
    grep -E "'(wp_presentation|zwp_linux_dmabuf_v1|wp_linux_drm_syncobj_manager_v1)'" "$out/protocols.log"
fi

if [[ $mode == vulkan || $mode == presentation ]]; then
    failed=0
    run_probe() {
        local name=$1 limit=$2 log="$out/$1.log" status=0
        shift 2
        env -u DISPLAY WAYLAND_DISPLAY=plico-mutter WAYLAND_DEBUG=client \
            timeout "$limit" "$@" >"$log" 2>&1 || status=$?
        printf '%s exit=%d ' "$name" "$status"
        awk '/wl_surface.*attach\(/ {a++} /wp_presentation_feedback.*presented\(/ {p++}
            END {printf "attachments=%d feedback=%d\n", a, p}' "$log"
        if ((status != 0)); then failed=1; fi
    }
    # VkPresentModeKHR values accepted by vkcube.
    for present in 'FIFO 2' 'Mailbox 1'; do
        read -r name value <<<"$present"
        run_probe "vkcube-$name" 10 env -u MESA_VK_WSI_PRESENT_MODE \
            vkcube --wsi wayland --present_mode "$value" --c 120
    done
    if [[ $mode == presentation ]]; then
        run_probe plico-default 25 env -u PLICO_TEST_OUTPUT_SCALE -u MESA_VK_WSI_PRESENT_MODE \
            "$bin" current_session_presents --ignored --nocapture --test-threads=1
        for name in fifo mailbox; do
            run_probe "plico-$name" 25 env -u PLICO_TEST_OUTPUT_SCALE MESA_VK_WSI_PRESENT_MODE="$name" \
                "$bin" current_session_presents --ignored --nocapture --test-threads=1
        done
    fi
    exit "$failed"
fi

env -u DISPLAY WAYLAND_DISPLAY=plico-mutter WAYLAND_DEBUG=client timeout 30 "$bin" >"$out/app.log" 2>&1 &
app=$!
wait_log() {
    local pattern=$1 from=${2:-1}
    for _ in {1..100}; do
        if tail -n "+$from" "$out/app.log" | grep -E "$pattern" >/dev/null; then return; fi
        kill -0 "$app" 2>/dev/null || break
        sleep .05
    done
    echo "Missing $pattern in $out/app.log" >&2
    tail -30 "$out/app.log" >&2
    return 1
}
wait_log '\.set_destination\(560, 380\)'
wait_log 'wl_keyboard#[0-9]+\.enter\('
xdotool key --delay 80 Tab Return Tab space Tab
xdotool key --delay 80 h e l l o
wait_log '\.set_surrounding_text\("hello", 5, 5\)'
start=$(wc -l <"$out/app.log")
xdotool key BackSpace
wait_log '\.set_surrounding_text\("hell", 4, 4\)' "$((start+1))"
for _ in {1..12}; do
    magick import -window root "$out/after-input.png"
    tesseract "$out/after-input.png" stdout --psm 11 >"$out/after-input.txt" 2>/dev/null
    if grep -Fxq 'Count: 1' "$out/after-input.txt" && grep -Fxq 'hell' "$out/after-input.txt"; then break; fi
    sleep .05
done
grep -Fx 'Count: 1' "$out/after-input.txt"
grep -Fx 'hell' "$out/after-input.txt"

start=$(wc -l <"$out/app.log")
extent=$(sed -nE 's/.*wl_output#[0-9]+\.mode\([13], ([0-9]+, [0-9]+), [0-9]+\)/\1/p' "$out/app.log" | sed -n '1p')
[[ -n "$extent" ]]
xdotool key alt+F10
wait_log "\\.set_destination\\($extent\\)" "$((start+1))"
magick import -window root "$out/maximized.png"
start=$(wc -l <"$out/app.log")
xdotool key alt+F10
wait_log '\.set_destination\(560, 380\)' "$((start+1))"
xdotool key alt+F4
wait "$app"
unset app
SESSION
BUS
