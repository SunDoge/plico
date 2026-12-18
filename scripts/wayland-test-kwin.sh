#!/usr/bin/env bash
# Source inside wayland_test_bus private-home. Never write desktop settings outside it.
[[ "$HOME" == "$XDG_RUNTIME_DIR" && "$XDG_CONFIG_HOME" == "$HOME/config" ]] || exit 1
mkdir -p "$XDG_CONFIG_HOME"
printf '[Windows]\nPlacement=Centered\n' >"$XDG_CONFIG_HOME/kwinrc"
kwin_wayland --no-lockscreen --wayland-display "$OUTER" --width 960 --height 720 \
    --socket "$WAYLAND_DISPLAY" >"$OUT/kwin.log" 2>&1 &
wm=$!
trap 'kill "$wm" ${app:-} 2>/dev/null || true; wait "$wm" || true' EXIT
for _ in {1..100}; do
    [[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]] && break
    sleep .05
done
[[ -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]
