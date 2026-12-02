"""Verify live-region priority on an isolated Linux accessibility bus.

Run under dbus-run-session and Xvfb; see docs/testing.md. The only argument
is the built Gallery executable.
"""
import subprocess
import sys

from atspi_support import Atspi, enable_screen_reader, find, wait


def main(executable):
    enable_screen_reader()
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
