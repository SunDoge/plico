#!/usr/bin/env bash
set -euo pipefail
source scripts/wayland-test-session.sh 1.25
unset DISPLAY
peer() {
    timeout 120 mise run test:rust -- -p plico-shell --test wayland_clipboard -- --ignored --exact "$1" --nocapture
}
check_key() {
    fakeland ctl key "$1"
    fakeland ctl wait window "title:^$2$" --timeout 5s
}
peer sender &
sender=$!
fakeland ctl wait window title:ClipSender --timeout 90s
fakeland ctl window focus --window 'title:^ClipSender$'
check_key ctrl+c Copied
peer receiver &
receiver=$!
fakeland ctl wait window title:ClipReceiver --timeout 30s
check_key l Listed
check_key ctrl+v Pasted
check_key r Received
printf '<b>caf\351</b>' | wl-copy --type 'text/HTML; charset="ISO-8859-1"'
check_key h QualifiedHtml
magick -size 3x2 xc:red jpg:- | wl-copy --type image/jpeg
check_key l ImageListed
check_key h ImageReceived
magick -size 3x2 xc:red -define webp:lossless=true webp:- | wl-copy --type image/webp
check_key j WebpReceived
fakeland ctl window focus --window title:Copied
check_key ctrl+c Copied
check_key x Cleared
check_key l Empty
check_key ctrl+c Copied
fakeland ctl clipboard set replacement
check_key x Cleared
check_key ctrl+v Replacement
(
    printf 'stalled selection' | wl-copy --foreground &
    holder=$!
    trap 'kill -CONT "$holder" 2>/dev/null || true; kill "$holder" 2>/dev/null || true; wait "$holder" || true' EXIT
    for _ in {1..80}; do
        if [[ $(fakeland ctl clipboard get) == 'stalled selection' ]]; then
            break
        fi
        sleep .05
    done
    [[ $(fakeland ctl clipboard get) == 'stalled selection' ]]
    kill -STOP "$holder"
    fakeland ctl window focus --window title:WebpReceived
    check_key w Reading
    fakeland ctl clipboard set replacement
    fakeland ctl wait window 'title:^ReadInvalidated$' --timeout 2s
    check_key ctrl+v ReplacementAfterRead
)
fakeland ctl window focus --window 'title:^Replacement$'
check_key ctrl+c Copied
fakeland ctl window close --window 'title:^Copied$'
fakeland ctl window focus --window 'title:^ReplacementAfterRead$'
check_key ctrl+v Pasted
fakeland ctl window close --window 'title:^Clip(Anchor|Sender)$'
fakeland ctl window close --window 'title:^Pasted$'
wait "$sender"
wait "$receiver"
