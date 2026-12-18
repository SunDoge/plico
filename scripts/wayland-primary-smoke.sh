#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --profile ci -p plico-window-wayland --example wayland-counter
source scripts/wayland-test-session.sh 1 560x380
unset DISPLAY
mkdir -p reports
out=$(mktemp -d reports/wayland-primary.XXXXXXXX)
echo "$out"
WAYLAND_DEBUG=client timeout 25 "${CARGO_TARGET_DIR:-target}/ci/examples/wayland-counter" >"$out/app.log" 2>&1 &
app=$!
win='title:Plico Wayland'
settle() { fakeland ctl wait settled "$win"; }
fakeland ctl wait window "$win" --timeout 10s
settle
printf 'ordinary' | timeout 20 wl-copy --foreground &
clipboard=$!
wait_for_text() {
    for _ in {1..40}; do
        if [[ $(timeout 1 wl-paste -n "${@:2}" 2>/dev/null) == "$1" ]]; then return; fi
        sleep .025
    done
    return 1
}
wait_for_text ordinary
fakeland ctl click --window "$win" 120 223
fakeland ctl type hello
fakeland ctl key ctrl+a
settle
wait_for_text hello -p
fakeland ctl click --window "$win" 240 223 middle
settle
grep -F 'set_surrounding_text("hellohello",' "$out/app.log"
printf '你好' | wl-copy -p --foreground &
peer=$!
trap 'kill -CONT "$peer" 2>/dev/null || true; kill "$peer" "$server" 2>/dev/null || true; wait "$server" || true' EXIT
wait_for_text 你好 -p
fakeland ctl click --window "$win" 240 223 middle
settle
grep -F 'set_surrounding_text("hellohello你好",' "$out/app.log"
request_count() { grep -cE 'zwp_primary_selection_offer_v1#[0-9]+\.receive\(' "$out/app.log"; }
before=$(request_count)
kill -STOP "$peer"
fakeland ctl click --window "$win" 240 223 middle
settle
[[ $(request_count) -eq $((before + 1)) ]]
printf 'fresh' | timeout 10 wl-copy -p --foreground &
replacement=$!
wait_for_text fresh -p
kill -CONT "$peer" 2>/dev/null || true
wait "$peer" || true
settle
if grep -Fq 'set_surrounding_text("hellohello你好你好' "$out/app.log"; then
    echo "Cancelled PRIMARY data reached the editor" >&2
    exit 1
fi
fakeland ctl click --window "$win" 250 223 middle
settle
grep -F 'set_surrounding_text("hellohello你好fresh",' "$out/app.log"
# An uppercase media type keeps wl-copy from adding UTF-8 aliases for these bytes.
latin1='TEXT/PLAIN; charset="ISO-8859-1"'
printf 'caf\351' | timeout 10 wl-copy -p --foreground --type "$latin1" &
latin_owner=$!
wait_for_text $'caf\xe9' -p --type "$latin1"
fakeland ctl click --window "$win" 250 223 middle
settle
grep -F 'set_surrounding_text("hellohello你好freshcafé",' "$out/app.log"
wait_for_text ordinary
kill "$latin_owner" "$replacement" "$peer" "$clipboard" "$app" 2>/dev/null || true
