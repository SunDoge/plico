"""Verify live-region priority on an isolated Linux accessibility bus.

Run under dbus-run-session and Xvfb; see docs/testing.md. The only argument
is the built Gallery executable.
"""
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib


def wait(check, process):
    deadline = time.monotonic() + 15
    context = GLib.MainContext.default()
    while time.monotonic() < deadline:
        while context.pending():
            context.iteration(False)
        if result := check():
            return result
        if process.poll() is not None:
            raise RuntimeError(f"Gallery exited with {process.returncode}")
        time.sleep(0.02)
    raise TimeoutError("Timed out waiting for the accessibility bus")


def find(root, name):
    root.clear_cache()
    if root.get_name() == name:
        return root
    for i in range(root.get_child_count()):
        child = root.get_child_at_index(i)
        if child and (match := find(child, name)):
            return match
    return None


def main(executable):
    subprocess.run([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method",
        "org.freedesktop.DBus.Properties.Set", "org.a11y.Status",
        "ScreenReaderEnabled", "<true>",
    ], check=True)
    heard = []
    def record(event, *_):
        heard.append((event.detail1, event.any_data))
    listener = Atspi.EventListener.new(record)
    assert listener.register("object:announcement")
    process = subprocess.Popen([executable, "--component", "alert--activity-log"])
    try:
        desktop = Atspi.get_desktop(0)
        complete = wait(lambda: find(desktop, "Complete upload"), process)
        fail = wait(lambda: find(desktop, "Report upload failure"), process)
        assert heard == [], heard
        assert complete.do_action(0)
        wait(lambda: len(heard) >= 1, process)
        assert fail.do_action(0)
        wait(lambda: len(heard) >= 2, process)
        assert fail.do_action(0)
        assert complete.do_action(0)
        wait(lambda: len(heard) >= 3, process)
        assert heard == [
            (1, "Upload 1 complete"),
            (2, "Upload failed Retry the upload."),
            (1, "Upload 2 complete"),
        ], heard
        print("Verified two polite updates and one assertive alert over AT-SPI.")
    finally:
        listener.deregister("object:announcement")
        process.terminate()
        process.wait(timeout=5)


if __name__ == "__main__":
    main(sys.argv[1])
