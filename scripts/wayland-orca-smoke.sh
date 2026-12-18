#!/usr/bin/env bash
# Orca's speech output log tests focus announcements without playing audio.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --profile ci --example counter
export COUNTER_BIN
COUNTER_BIN=$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/counter")
source scripts/wayland-test-bus.sh
wayland_test_bus <<'SESSION'
unset DISPLAY NO_AT_BRIDGE AT_SPI_BUS_ADDRESS
source scripts/wayland-test-session.sh 1.75 640x480
export HOME="$XDG_RUNTIME_DIR" XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config"
export XDG_DATA_HOME="$XDG_RUNTIME_DIR/data" XDG_CACHE_HOME="$XDG_RUNTIME_DIR/cache"
export GSETTINGS_BACKEND=memory GDK_BACKEND=wayland LC_ALL=C.UTF-8
log="$XDG_RUNTIME_DIR/orca.log"
# Orca runs xkbcomp against DISPLAY at startup. Only the reader gets a
# disposable X server. Plico uses the Wayland socket and the private AT-SPI bus.
xvfb-run -a bash -c 'echo "$$" >"$XDG_RUNTIME_DIR/reader.pid"; exec orca -d speech -d braille --debug-file "$1"' _ "$log" &
reader=$!
# Debug output is block buffered. Check announcements only after Orca exits.
for _ in {1..100}; do
    if grep -Fq 'registering listener for: object:state-changed:focused' "$log" 2>/dev/null; then break; fi
    kill -0 "$reader"
    sleep .05
done
address=$(gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.a11y.Bus.GetAddress | cut -d"'" -f2)
AT_SPI_BUS_ADDRESS="$address" "$COUNTER_BIN" &
app=$!
fakeland ctl wait window title:counter
sleep .7
for _ in {1..3}; do
    fakeland ctl key Tab
    sleep .25
done
kill "$(cat "$XDG_RUNTIME_DIR/reader.pid")"
wait "$reader" || true
fakeland ctl window close
wait "$app"
grep -F "SPEECH OUTPUT: 'Local and global counters frame" "$log"
for name in '−' '+' Reset; do
    grep -F "SPEECH OUTPUT: '$name button" "$log"
done
SESSION
