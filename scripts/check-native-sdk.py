#!/usr/bin/env python3
"""Exercise the dynamically and statically linked SDK clients on X11."""

import argparse
from pathlib import Path
import subprocess
import tempfile

from plico_smoke import WindowApp, Xvfb


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dynamic", type=Path)
    parser.add_argument("static", type=Path)
    args = parser.parse_args()
    binaries = {"dynamic": args.dynamic.resolve(), "static": args.static.resolve()}
    for name, binary in binaries.items():
        elf = subprocess.check_output(["readelf", "-d", binary], text=True)
        dependencies = "\n".join(line for line in elf.splitlines() if "(NEEDED)" in line)
        assert ("[libplico.so]" in dependencies) == (name == "dynamic"), dependencies
        assert "[libcounter_ui.so]" not in dependencies, dependencies

    with tempfile.TemporaryDirectory(prefix="plico-sdk-") as directory:
        scratch = Path(directory)
        with Xvfb() as display:
            for name, binary in binaries.items():
                with WindowApp(binary, display.env(), scratch / f"{name}.log") as app:
                    app.wait_for_frame(scratch / f"{name}.png")
                    app.focus()
                    app.run("xdotool", "key", "Tab", "Return")
                    app.wait(lambda: "Counter: 1" in app.log_text, f"{name} counter did not increment")
                    app.run("xdotool", "key", "Tab", "Return")
                    app.wait(lambda: "Counter: 0" in app.log_text, f"{name} counter did not reset")
                    app.assert_log_clean()
                print(f"{name}: opened window, incremented, reset")


if __name__ == "__main__":
    main()
