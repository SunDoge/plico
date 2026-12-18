#!/usr/bin/env bash
# Source from the Linux window smoke tests to share one isolated session.
command -v fakeland >/dev/null
export WAYLAND_DISPLAY=plico-smoke-$$
export FAKELAND_SOCKET="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY.sock"
unset WAYLAND_SOCKET PLICO_PERFORMANCE_HUD PLICO_FRAME_FILE PLICO_RECORD_DIR
a11y=(--no-a11y)
if [[ ${3:-} == a11y ]]; then a11y=(); fi
config="{}"
if [[ ${4:-} == touch ]]; then
    config='{"input":{"touch":true}}'
fi
fakeland serve --config /dev/stdin --window-policy "floating:${2:-560x380}" --output 1920x1080@120 \
    --scale "${1:-1.75}" "${a11y[@]}" --socket "$FAKELAND_SOCKET" --socket-name "$WAYLAND_DISPLAY" <<<"$config" &
server=$!
trap 'kill "$server" 2>/dev/null || true; wait "$server" || true' EXIT
for _ in {1..100}; do
    [[ -S "$FAKELAND_SOCKET" ]] && break
    sleep .05
done
[[ -S "$FAKELAND_SOCKET" ]]
