"""Helpers for Gallery tests on an isolated Linux accessibility bus."""
import subprocess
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


def enable_screen_reader():
    subprocess.run([
        "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
        "--object-path", "/org/a11y/bus", "--method",
        "org.freedesktop.DBus.Properties.Set", "org.a11y.Status",
        "ScreenReaderEnabled", "<true>",
    ], check=True)
