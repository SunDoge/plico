"""Drive system-owned dialogs by resource ID, then verify Rust received each verdict."""
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

serial, package = sys.argv[1:]


def shell(*args):
    return subprocess.run(["adb", "-s", serial, "shell", *args], capture_output=True, text=True, timeout=15).stdout


def wait_for(description, read, accepts):
    deadline = time.monotonic() + 40
    while time.monotonic() < deadline:
        value = read()
        if accepts(value):
            return value
        if isinstance(value, str) and value.startswith("fail "):
            raise RuntimeError(value)
        time.sleep(0.25)
    raise TimeoutError(f"{description}: {value!s:.500}")


def phase(name):
    wait_for(name, lambda: shell("run-as", package, "cat", "files/permission-phase").strip(), lambda s: s == name)


def hierarchy():
    path = "/data/local/tmp/plico-permissionflow-test.xml"
    shell("uiautomator", "dump", path)
    dump = shell("cat", path)
    shell("rm", "-f", path)
    return dump


def click(resource):
    def button():
        dump = hierarchy()
        if "</hierarchy>" not in dump:
            return None
        root = ET.fromstring(dump[dump.index("<?xml"):dump.index("</hierarchy>") + len("</hierarchy>")])
        for node in root.iter("node"):
            if node.get("resource-id", "").endswith(":id/" + resource):
                x, y, right, bottom = map(int, re.findall(r"\d+", node.attrib["bounds"]))
                return (x + right) // 2, (y + bottom) // 2
    x, y = wait_for(resource, button, bool)
    shell("input", "tap", str(x), str(y))


phase("deny")
click("permission_deny_button")
phase("allow")
click("permission_allow_foreground_only_button")
phase("pass")
wait_for("app details", hierarchy,
         lambda text: "com.android.settings" in text and "Plico Permission Test" in text)
print("Android permission checks, cancellation, denial, grant, cached grant and settings passed")

if shell("pm", "clear", package).strip() != "Success":
    raise RuntimeError("could not reset the fixture")
shell("run-as", package, "mkdir", "-p", "files")
shell("run-as", package, "touch", "files/close-mode")
shell("am", "start", "-n", f"{package}/dev.plico.CloseProbeActivity")
phase("pass")
print("Destroyed Activity released its pending Rust worker")
