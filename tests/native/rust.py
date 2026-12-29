"""Keep libtest's output and reject stale filters that ran zero tests."""

import re
import subprocess
import sys
from pathlib import Path
from threading import Timer

ROOT = Path(__file__).resolve().parents[2]
CARGO_TEST = ["cargo", "test", "--locked", "--profile", "ci"]
TIMEOUT = 20 * 60
ANSI = re.compile(rb"\x1b\[[0-9;]*m")
RESULT = re.compile(rb"^test result: ok\. (\d+) passed;")


def run(command, *, cwd=ROOT, log=None, verify=True, timeout=TIMEOUT):
    passed = 0
    stderr = subprocess.STDOUT if log is not None else None
    with subprocess.Popen(command, cwd=cwd, stdout=subprocess.PIPE, stderr=stderr) as child:
        timer = Timer(timeout, child.kill) if timeout else None
        if timer:
            timer.start()
        try:
            for line in child.stdout:
                sys.stdout.buffer.write(line)
                sys.stdout.buffer.flush()
                if log is not None:
                    log.write(line)
                if match := RESULT.match(ANSI.sub(b"", line)):
                    passed += int(match[1])
            status = child.wait()
        finally:
            if timer:
                timer.cancel()
    if status:
        raise subprocess.CalledProcessError(status, command)
    if verify and not passed:
        raise SystemExit(f"No Rust tests executed: {subprocess.list2cmdline(command)}")
    return passed


if __name__ == "__main__":
    args = sys.argv[1:]
    inspect = {"--no-run", "--list", "--help", "-h", "--version", "-V"}
    try:
        run([*CARGO_TEST, *args], timeout=None, verify=not inspect.intersection(args))
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
