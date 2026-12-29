#!/usr/bin/env bash
set -euo pipefail
source scripts/wayland-test-session.sh 1.25

gtk_peer=${1:-none}
case "$gtk_peer" in
    none|sender|receiver) ;;
    move) export PLICO_TEST_MOVE_DROP=1 ;;
    reject-move) export PLICO_TEST_MOVE_DROP=1 PLICO_TEST_REJECT_DROP=1 ;;
    *) echo "Usage: $0 [sender|receiver|move|reject-move]" >&2; exit 2 ;;
esac

log=$(mktemp)
trap 'rm -f -- "$log"; kill "$server" 2>/dev/null || true; wait "$server" || true' EXIT

peer() {
    if [[ "$gtk_peer" == "$1" ]]; then
        LC_ALL=C GDK_BACKEND=wayland GSK_RENDERER=cairo GTK_A11Y=none \
            timeout 120 /usr/bin/python3 scripts/wayland-drag-gtk.py "$1"
        return
    fi
    if [[ "$gtk_peer" == reject-move && "$1" == receiver ]]; then
        WAYLAND_DEBUG=client timeout 120 mise run test:rust -- -p plico-window-wayland --test drag -- --ignored --exact "$1" --nocapture >"$log" 2>&1
    else
        timeout 120 mise run test:rust -- -p plico-window-wayland --test drag -- --ignored --exact "$1" --nocapture
    fi
}
peer receiver &
receiver=$!
fakeland ctl wait window title:DragReceiver --timeout 90s
fakeland ctl window float 600,100,320,240 --window title:DragReceiver
peer sender &
sender=$!
fakeland ctl wait window title:DragSender --timeout 30s
fakeland ctl window float 100,100,320,240 --window title:DragSender
fakeland ctl wait settled title:DragSender
fakeland ctl drag 180 180 740 180 --duration 600ms
if [[ "$gtk_peer" == reject-move ]]; then
    fakeland ctl wait window title:DropRejected --timeout 4s || { tail -60 "$log" >&2; exit 1; }
    fakeland ctl window close --window title:DropRejected
    wait "$receiver" || { tail -60 "$log" >&2; exit 1; }
    grep -Eq 'wl_data_offer#[0-9]+\.receive\(' "$log"
    if grep -Eq 'wl_data_offer#[0-9]+\.finish\(' "$log"; then
        echo 'Rejected move sent a successful drop acknowledgment' >&2
        exit 1
    fi
    fakeland ctl window close --window 'title:^(DragSender|TransferCanceled)$'
    wait "$sender"
    exit 0
fi
fakeland ctl wait window title:TransferComplete --timeout 4s
if [[ "$gtk_peer" == receiver ]]; then
    fakeland ctl wait window title:ReceivedByGtk --timeout 4s
    fakeland ctl window close --window title:ReceivedByGtk
else
    fakeland ctl window close --window title:DragReceiver
fi
fakeland ctl window close --window title:TransferComplete
wait "$receiver"
wait "$sender"
