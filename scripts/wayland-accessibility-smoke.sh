#!/usr/bin/env bash
# Drive the actual AT-SPI action without pointer fallback or a shared session bus.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --profile ci --example counter
export TITLE_PROBE_BIN
TITLE_PROBE_BIN=$(cargo test --locked --profile ci -p plico-shell --test native_windows \
    --no-run --message-format=json | jq -er 'select(.reason == "compiler-artifact" and .target.name == "native_windows") | .executable')
source scripts/wayland-test-bus.sh
wayland_test_bus <<'SESSION'
unset DISPLAY NO_AT_BRIDGE AT_SPI_BUS_ADDRESS
source scripts/wayland-test-session.sh 1.75 640x480 a11y
fakeland ctl launch --wait 10s -- "$(realpath "${CARGO_TARGET_DIR:-target}/ci/examples/counter")"
wait_tree() {
    for _ in {1..80}; do
        if fakeland ctl a11y tree --json >"$XDG_RUNTIME_DIR/tree.json" 2>"$XDG_RUNTIME_DIR/tree-error.log" &&
            jq -e "$1" "$XDG_RUNTIME_DIR/tree.json" >/dev/null; then
            return 0
        fi
        sleep .05
    done
    cat "$XDG_RUNTIME_DIR/tree-error.log" >&2
    fakeland ctl a11y apps >&2
    return 1
}
wait_tree '[.tree.children[] | select(.role=="label" and .name=="0")] | length == 4'
button=$(jq -er 'first(.tree.children[] | select(.role=="button" and .name=="+")).id' "$XDG_RUNTIME_DIR/tree.json")
fakeland ctl a11y click "$button" --action-only
wait_tree '[.tree.children[] | select(.role=="label" and .name=="1")] | length == 1'
fakeland ctl window close
fakeland ctl launch --wait 10s -- "$TITLE_PROBE_BIN" --exact accessibility_window_title_probe --ignored --nocapture
verify_title() {
    wait_tree ".tree.name == \"$1\"" || { fakeland ctl logs >&2; return 1; }
}
verify_title "Initial accessible title"
fakeland ctl key F2
verify_title "Updated accessible title"
old_window=$(fakeland ctl windows | awk '/title="Updated accessible title"/ {print $1}')
[[ -n "$old_window" ]]
fakeland ctl key F4
new_window=
for _ in {1..80}; do
    new_window=$(fakeland ctl windows | awk '/title="Updated accessible title"/ {print $1}')
    if [[ -n "$new_window" && "$new_window" != "$old_window" ]]; then
        break
    fi
    sleep .05
done
[[ -n "$new_window" && "$new_window" != "$old_window" ]] || { fakeland ctl logs >&2; exit 1; }
verify_title "Updated accessible title"
fakeland ctl window focus --window 'title:^Updated accessible title$'
fakeland ctl key F3
verify_title "Initial accessible title"
fakeland ctl window close
for _ in {1..80}; do
    if fakeland ctl logs | grep -F 'test result: ok. 1 passed'; then
        exit 0
    fi
    sleep .05
done
fakeland ctl logs >&2
exit 1
SESSION
