#!/usr/bin/env bash
# Deliver protocol events through the compositor, independently of physical input.
set -euo pipefail
source scripts/wayland-test-session.sh 1.75 560x380 no-a11y touch
timeout 120 mise run test:rust -- -p plico-window-wayland --test input -- contact_identity_and_gesture_coordinates --exact --ignored --nocapture &
app=$!
fakeland ctl wait window title:InputProbe --timeout 90s
fakeland ctl wait settled title:InputProbe
fakeland ctl raw inject '{
    "primitives": [
        {"type":"touch_down","id":3,"pos":{"type":"window","x":41.5,"y":76.25}},
        {"type":"touch_down","id":5,"pos":{"type":"window","x":100,"y":75}},
        {"type":"touch_frame"},
        {"type":"touch_motion","id":5,"pos":{"type":"window","x":120.5,"y":82.25}},
        {"type":"touch_up","id":3},
        {"type":"touch_frame"},
        {"type":"touch_up","id":5},
        {"type":"touch_frame"},
        {"type":"touch_down","id":3,"pos":{"type":"window","x":170,"y":55}},
        {"type":"touch_up","id":3},
        {"type":"touch_frame"},
        {"type":"pointer_motion","pos":{"type":"window","x":89.5,"y":72.25}},
        {"type":"pointer_frame"},
        {"type":"pinch_begin","fingers":2},
        {"type":"pinch_update","dx":3.25,"dy":-2,"scale":1.5,"rotation":30},
        {"type":"pinch_update","dx":0,"dy":0,"scale":1.875,"rotation":-10},
        {"type":"pinch_end","cancelled":false},
        {"type":"swipe_begin","fingers":3},
        {"type":"pointer_motion","pos":{"type":"window","x":210,"y":128}},
        {"type":"pointer_frame"},
        {"type":"swipe_update","dx":10.5,"dy":-5},
        {"type":"swipe_end","cancelled":true},
        {"type":"pointer_motion","pos":{"type":"window","x":89.5,"y":72.25}},
        {"type":"pointer_frame"},
        {"type":"hold_begin","fingers":2},
        {"type":"hold_end","cancelled":false},
        {"type":"hold_begin","fingers":3},
        {"type":"hold_end","cancelled":true}
    ]
}' >/dev/null
fakeland ctl scroll --window title:InputProbe 89.5 72.25 7.5
fakeland ctl scroll --window title:InputProbe 89.5 72.25 15
fakeland ctl scroll --finger --window title:InputProbe 89.5 72.25 9
# BTN_SIDE, BTN_EXTRA, BTN_BACK, BTN_FORWARD, BTN_TASK.
for button in 275 276 278 277 279; do
    fakeland ctl click --window title:InputProbe 89.5 72.25 "$button"
done
fakeland ctl key Escape
wait "$app"
