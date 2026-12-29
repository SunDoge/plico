"""Prepare a browser fixture with the wasm-bindgen CLI matching Cargo.lock."""

import os
import subprocess
import sys
from pathlib import Path

import tomllib

artifact, output = sys.argv[1:]
target = Path(os.environ.get("CARGO_TARGET_DIR") or "target")
with open("Cargo.lock", "rb") as lock:
    packages = tomllib.load(lock)["package"]
(version,) = (pkg["version"] for pkg in packages if pkg["name"] == "wasm-bindgen")
subprocess.run(
    [
        "mise",
        "exec",
        f"github:wasm-bindgen/wasm-bindgen@{version}",
        "--",
        "wasm-bindgen",
        "--target",
        "web",
        "--remove-name-section",
        "--out-dir",
        target / output,
        target / "wasm32-unknown-unknown" / "ci" / artifact,
    ],
    check=True,
    timeout=120,
)
