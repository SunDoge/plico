#!/usr/bin/env bash
set -euo pipefail
source scripts/wayland-test-session.sh
log=$(mktemp)
trap 'rm -f -- "$log"; kill "$server" 2>/dev/null || true; wait "$server" || true' EXIT
PLICO_WGPU_ASYNC_SURFACE=${PLICO_WGPU_ASYNC_SURFACE:-1} WAYLAND_DEBUG=client \
    timeout 120 mise run test:rust -- -p plico-window-wayland --test suspend -- --ignored --nocapture >"$log" 2>&1 ||
    { tail -60 "$log" >&2; exit 1; }
awk '
    /^idle-phase / { phase = $2 }
    /zwp_idle_inhibit_manager_v1#[0-9]+\.create_inhibitor\(/ {
        transitions = transitions " " phase ":create"
    }
    /zwp_idle_inhibitor_v1#[0-9]+\.destroy\(/ {
        transitions = transitions " " phase ":destroy"
    }
    END {
        expected = " playing:create suspended:destroy resumed:create paused:destroy playing-again:create closed:destroy"
        if (transitions != expected) {
            print "Unexpected idle inhibition lifecycle:" transitions > "/dev/stderr"
            exit 1
        }
    }
' "$log"
grep 'test result:' "$log"
