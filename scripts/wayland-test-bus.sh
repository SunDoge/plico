#!/usr/bin/env bash
# Source from desktop integration tests. Feed the session script via stdin.
wayland_test_bus() (
    set -euo pipefail
    test_dir=$(mktemp -d)
    # A private document portal can take a moment to release its FUSE mount.
    cleanup() {
        for _ in {1..100}; do
            # FUSE may disappear between the mount check and directory
            # removal. Only recurse once the portal mount point is gone.
            if [[ ! -e "$test_dir/doc" ]] || rmdir -- "$test_dir/doc" 2>/dev/null; then
                if rm -rf --one-file-system -- "$test_dir"; then
                    return
                fi
            fi
            sleep .05
        done
        echo "Portal still mounted, keeping $test_dir" >&2
    }
    trap cleanup EXIT
    if [[ ${1:-} == private-home ]]; then
        export HOME="$test_dir" XDG_CONFIG_HOME="$test_dir/config"
        export XDG_CACHE_HOME="$test_dir/cache" XDG_DATA_HOME="$test_dir/data"
        export XDG_STATE_HOME="$test_dir/state"
    fi
    XDG_RUNTIME_DIR="$test_dir" dbus-run-session -- bash -euo pipefail
)
