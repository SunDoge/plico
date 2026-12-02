"""Exercise the desktop popup window and its nested commands over Linux AT-SPI."""
import subprocess
import sys

from atspi_support import Atspi, enable_screen_reader, find, wait


def main(executable):
    enable_screen_reader()
    with subprocess.Popen([executable, "--component", "native-menu"]) as app:
        try:
            desktop = Atspi.get_desktop(0)

            def item(name):
                return wait(lambda: find(desktop, name), app)

            trigger = item("Desktop menu")
            windows = subprocess.check_output(
                ["xdotool", "search", "--onlyvisible", "--pid", str(app.pid)], text=True
            )
            subprocess.run(["xdotool", "windowfocus", "--sync", windows.splitlines()[0]], check=True)
            assert trigger.do_action(0)
            assert item("Export").do_action(0)
            submenu = item("PDF").get_parent()
            disabled = wait(lambda: find(submenu, "SVG"), app)
            assert disabled.get_n_actions() == 0
            assert item("PDF").do_action(0)
            item("Exported as PDF")
            wait(lambda: find(desktop, "PDF") is None, app)
            assert trigger.do_action(0)
            assert item("Export").do_action(0)
            item("PDF")
            subprocess.run(["xdotool", "key", "Escape"], check=True)
            item("Duplicate")
            subprocess.run(["xdotool", "key", "Escape"], check=True)
            wait(lambda: find(desktop, "Duplicate") is None, app)
            item("Exported as PDF")
            assert trigger.do_action(0)
            assert item("Duplicate").do_action(0)
            item("Duplicated")
            print("Verified submenu navigation, disabled state, selection, keyboard dismissal and reopening over AT-SPI.")
        finally:
            app.terminate()


if __name__ == "__main__":
    main(sys.argv[1])
