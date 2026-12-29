#!/usr/bin/env bash
set -euo pipefail
source scripts/wayland-test-bus.sh
wayland_test_bus <<'SESSION'
unset DISPLAY
source scripts/wayland-test-session.sh 1 780x550
dir="$XDG_RUNTIME_DIR/DndSource"
mkdir "$dir"
echo 'input' >"$dir/你好 #1.txt"
export PLICO_TEST_DROP_FILE="$dir/你好 #1.txt"
timeout 120 mise run test:rust -- -p plico-window-wayland --test drag -- --ignored --exact file_receiver --nocapture &
receiver=$!
fakeland ctl wait window title:DragReceiver --timeout 90s
fakeland ctl window float 960,100,320,240 --window title:DragReceiver
HOME="$XDG_RUNTIME_DIR" XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config" XDG_DATA_HOME="$XDG_RUNTIME_DIR/data" XDG_CACHE_HOME="$XDG_RUNTIME_DIR/cache" QT_QPA_PLATFORM=wayland dolphin "$dir" &
pid=$!
fakeland ctl wait window title:DndSource --timeout 6s
fakeland ctl window float 50,50,780,550 --window title:DndSource
sleep .5
fakeland ctl drag 375 170 1080 210 --duration 800ms
fakeland ctl wait window title:TransferComplete --timeout 5s
test "$(cat "$PLICO_TEST_DROP_FILE")" = input
fakeland ctl window close --window title:TransferComplete
wait "$receiver"
fakeland ctl window close --window title:DndSource
wait "$pid"
SESSION
