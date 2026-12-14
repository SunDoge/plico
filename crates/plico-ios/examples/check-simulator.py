"""Exercise the installed counter on a portrait 1206 × 2622 iPhone 17 Pro."""

import os
import subprocess
import time


def sim(*args):
    return subprocess.check_output(
        [os.getenv("X86SIM", "x86sim"), "--phone", "plico", *args],
        text=True,
        timeout=45,
    )


def wait_for(*labels):
    print("Waiting for", labels, flush=True)
    deadline = time.monotonic() + 30
    while True:
        snapshot = sim("snapshot", "--all")
        if (
            "Speed up your typing by sliding your finger" in snapshot
            and 'button "Continue"' in snapshot
        ):
            sim("tap", "Continue")
        if all(label in snapshot for label in labels):
            return snapshot
        if time.monotonic() >= deadline:
            raise AssertionError(f"Expected {labels!r} in\n{snapshot}")
        time.sleep(0.25)


sim("launch", "--terminate-running-process", "dev.naiwa.plicoprobe")
initial = wait_for('button "Increment"', 'text "Count  0"')
reset = next(line for line in initial.splitlines() if 'button "Reset"' in line)
rest_position = reset[reset.index('button "Reset"') :]
sim("ax-action", "activate", "Increment")
wait_for('text "Count  1"')
sim("ax-action", "activate", "Name")
wait_for('key "delete"')
hidden = "software keyboard hidden" in sim("keyboard", "status")
try:
    if hidden:
        sim("keyboard", "software", "on")
    wait_for('key "a" (')
    # US English software keyboard. Allow the slide-in animation to settle.
    time.sleep(0.6)
    for x in ("135", "255", "380"):
        sim("tap", x, "2080")
    wait_for('"Name" value="asd"', 'text "asd"')
    sim("tap", "1135", "2250")
    wait_for('"Name" value="as"', 'text "as"')
finally:
    if hidden:
        sim("keyboard", "software", "off")

sim("tap", "Reset")
wait_for('text "Count  0"', 'text "as"', rest_position)
sim("swipe", "2", "1450", "980", "1450", "400")
wait_for('text "Plico"', 'text "Count  0"')
print("Counter, accessibility, typing, deletion and edge back passed")
