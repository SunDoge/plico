#!/usr/bin/env python3
"""Build and archive the desktop Plico C ABI for Linux x86-64."""

import argparse
import ctypes
import json
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-unknown-linux-gnu"
LIBRARIES = ("libplico.so", "libplico.a")


def package(toolchain, output):
    rustup = ["rustup", "run", toolchain]
    rust_info = subprocess.check_output([*rustup, "rustc", "-vV"], text=True)
    rust = dict(line.split(": ", 1) for line in rust_info.splitlines() if ": " in line)
    if rust["host"] != TARGET:
        raise SystemExit(f"The SDK build currently requires a {TARGET} host, got {rust['host']}")

    command = [
        *rustup, "cargo", "rustc", "--locked", "--release", "-p", "plico-ffi",
        "--features", "desktop", "--lib", "--message-format=json",
        "--", "--print", "native-static-libs",
    ]
    artifacts = {}
    native_libraries = None
    with subprocess.Popen(command, cwd=ROOT, stdout=subprocess.PIPE, text=True) as cargo:
        for line in cargo.stdout:
            try:
                event = json.loads(line)
            except ValueError:
                print(line, end="", file=sys.stderr)
                continue
            if event["reason"] == "compiler-message":
                message = event["message"]
                print(message.get("rendered") or "", end="", file=sys.stderr)
                if message["message"].startswith("native-static-libs: "):
                    native_libraries = shlex.split(message["message"].split(": ", 1)[1])
            if event["reason"] == "compiler-artifact" and event["target"]["name"] == "plico":
                for filename in event["filenames"]:
                    path = Path(filename)
                    if path.name in LIBRARIES:
                        artifacts[path.name] = path
        if status := cargo.wait():
            raise SystemExit(status)
    if set(artifacts) != set(LIBRARIES) or not native_libraries:
        raise SystemExit("Cargo did not report both Plico libraries and the native static link flags")

    output.mkdir(parents=True, exist_ok=True)
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    dirty = bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True))
    bundle_name = f"plico-sdk-{version}-{TARGET}"
    with tempfile.TemporaryDirectory(dir=output) as directory:
        staging = Path(directory)
        bundle = staging / bundle_name
        libraries = bundle / "lib"
        libraries.mkdir(parents=True)
        for name, path in artifacts.items():
            shutil.copy2(path, libraries / name)
        includes = bundle / "include"
        includes.mkdir()
        shutil.copy2(ROOT / "crates/plico-ffi/include/plico.h", includes)
        shutil.copy2(ROOT / "LICENSE", bundle)

        library = ctypes.CDLL(str(libraries / "libplico.so"))
        library.plico_abi_version.restype = ctypes.c_size_t
        manifest = {
            "format": 1,
            "version": version,
            "target": TARGET,
            "abi": library.plico_abi_version(),
            "rustc": rust["release"],
            "rustc_commit": rust["commit-hash"],
            "revision": revision,
            "source_dirty": dirty,
            "native_static_libraries": native_libraries,
        }
        (bundle / "sdk.json").write_text(json.dumps(manifest, indent=2) + "\n")
        archive = staging / f"{bundle_name}.tar.zst"
        subprocess.run(
            ["tar", "--use-compress-program=zstd -3 -T2", "-cf", archive, "-C", staging, bundle_name],
            check=True,
        )
        result = output / archive.name
        archive.replace(result)
    print(result)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--toolchain", default="1.100.1")
    parser.add_argument("--out-dir", type=Path, default=ROOT / "reports/native-sdk")
    args = parser.parse_args()
    package(args.toolchain, args.out_dir.resolve())


if __name__ == "__main__":
    main()
