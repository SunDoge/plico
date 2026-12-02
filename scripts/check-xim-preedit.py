"""Check same-field pointer placement using the real Fcitx5 Pinyin XIM engine."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from atspi_support import Atspi, enable_screen_reader, find, wait


def command(*args):
    return subprocess.check_output(args, text=True).strip()


def setup_profile(directory):
    for key in ("XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME", "XDG_RUNTIME_DIR"):
        path = directory / key
        path.mkdir(mode=0o700)
        os.environ[key] = str(path)
    config = Path(os.environ["XDG_CONFIG_HOME"]) / "fcitx5"
    (config / "conf").mkdir(parents=True)
    (config / "profile").write_text(
        "[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=pinyin\n"
        "[Groups/0/Items/0]\nName=keyboard-us\n[Groups/0/Items/1]\nName=pinyin\n"
        "[GroupOrder]\n0=Default\n"
    )
    (config / "conf/xim.conf").write_text("UseOnTheSpot=True\n")
    (config / "conf/pinyin.conf").write_text("PreeditMode=Commit preview\n")


def exercise(executable):
    enable_screen_reader()
    with subprocess.Popen([executable, "--component", "text-input"]) as app:
        try:
            field = wait(lambda: find(Atspi.get_desktop(0), "Project name"), app)
            rect = field.get_extents(Atspi.CoordType.SCREEN)
            windows = command("xdotool", "search", "--onlyvisible", "--pid", str(app.pid))
            command("xdotool", "windowfocus", "--sync", windows.splitlines()[0])

            def click(offset):
                command("xdotool", "mousemove", str(rect.x + offset),
                        str(rect.y + rect.height // 2), "click", "1")

            def value():
                field.clear_cache()
                return Atspi.Text.get_text(field, 0, -1)

            click(rect.width // 2)
            command("xdotool", "key", "ctrl+a", "BackSpace")
            wait(lambda: value() == "", app)
            command("fcitx5-remote", "-s", "pinyin")
            command("fcitx5-remote", "-o")
            wait(lambda: command("fcitx5-remote", "-n") == "pinyin", app)
            command("xdotool", "type", "--delay", "100", "nihao")
            assert value() == "", "Candidate was already committed before the click"
            click(6)
            wait(lambda: value() == "你好", app)
            command("fcitx5-remote", "-c")
            command("xdotool", "type", "X")
            wait(lambda: value() == "X你好", app)
            print("Verified the committed candidate and caret placement over Fcitx5 XIM.")
        finally:
            app.terminate()


def main(executable):
    with tempfile.TemporaryDirectory() as directory:
        setup_profile(Path(directory))
        os.environ["XMODIFIERS"] = "@im=fcitx"
        with subprocess.Popen(["fcitx5", "-D", "--disable", "cloudpinyin,wayland,waylandim"]) as ime:
            try:
                deadline = time.monotonic() + 10
                while subprocess.run(["fcitx5-remote", "--check"],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode:
                    if ime.poll() is not None or time.monotonic() >= deadline:
                        raise RuntimeError("Fcitx5 did not acquire the session bus")
                    time.sleep(0.05)
                exercise(executable)
            finally:
                ime.terminate()


if __name__ == "__main__":
    main(sys.argv[1])
