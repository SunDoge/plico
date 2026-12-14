"""Build Plico.app for an ARM64 simulator using Xcode or x86Sim link stubs."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

EXAMPLES = Path(__file__).resolve().parent
ROOT = EXAMPLES.parents[2]
TARGET = "aarch64-apple-ios-sim"


def build(work):
    # Keep the simulator-only wgpu workaround out of the real workspace lockfile.
    manifest = work / "Cargo.toml"
    manifest.write_text(f"""
[workspace]
[package]
name = "plico-simulator"
version = "0.1.0"
edition = "2024"
[[bin]]
name = "Plico"
path = {json.dumps(str(EXAMPLES / "ios_counter.rs"))}
[dependencies]
plico-renderer = {{ path = {json.dumps(str(ROOT / "crates/plico-renderer"))} }}
plico-ios = {{ path = {json.dumps(str(EXAMPLES.parent))} }}
plico-tree = {{ path = {json.dumps(str(ROOT / "crates/plico-tree"))} }}
[profile.dev]
debug = 0
panic = "abort"
""")
    shutil.copy(ROOT / "Cargo.lock", work / "Cargo.lock")
    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--format-version=1",
                "--filter-platform",
                TARGET,
            ],
            cwd=work,
        )
    )
    (hal,) = [p for p in metadata["packages"] if p["name"] == "wgpu-hal"]
    if hal["version"] != "31.0.1":
        sys.exit("Recheck the simulator Metal ICB probe before changing wgpu-hal.")
    # MTLSimDevice implements the selector but aborts on a probe. Strict WebGPU
    # mode would also skip the probe, but rejects this adapter altogether.
    shutil.copytree(Path(hal["manifest_path"]).parent, work / "hal")
    adapter = work / "hal/src/metal/adapter.rs"
    code = adapter.read_text()
    probe = "let probe_allowed = render_icb_probe_allowed("
    if code.count(probe) != 1:
        sys.exit("Unexpected Metal probe in wgpu-hal")
    adapter.write_text(
        code.replace(
            probe,
            'let probe_allowed = !cfg!(target_abi = "sim") && render_icb_probe_allowed(',
        )
    )
    with manifest.open("a") as file:
        file.write('\n[patch.crates-io]\nwgpu-hal = { path = "hal" }\n')
    env = dict(os.environ, IPHONEOS_DEPLOYMENT_TARGET="17.0")
    if sys.platform == "linux":
        sdk = Path(env.get("SDKROOT", ""))
        if not sdk.is_absolute() or not (sdk / "usr/lib/libSystem.tbd").exists():
            sys.exit("Set SDKROOT to the absolute path of the simulator SDK.")
        host = subprocess.check_output(["rustc", "--print", "target-libdir"], text=True)
        linker = Path(host.strip()).parent / "bin/gcc-ld/ld64.lld"
        # rustc treats the ld64.lld filename as a C driver. Use the Darwin
        # linker ABI directly, without Linux cc or an Xcode installation.
        wrapper = work / "ld"
        wrapper.write_text('#!/bin/sh\nexec "$PLICO_LD64" "$@"\n')
        wrapper.chmod(0o755)
        env["PLICO_LD64"] = str(linker)
        env["CARGO_TARGET_AARCH64_APPLE_IOS_SIM_LINKER"] = str(wrapper)
    output = ROOT / "target/ios-simulator"
    subprocess.run(
        ["cargo", "build", "--target", TARGET, "--target-dir", output],
        cwd=work,
        env=env,
        check=True,
    )
    bundle = output / "Plico.app"
    bundle.mkdir(exist_ok=True)
    shutil.copy(output / TARGET / "debug/Plico", bundle)
    shutil.copy(EXAMPLES / "Info.plist", bundle)
    shutil.copy(ROOT / "backend/examples/web-preview/public/FONT-LICENSE.txt", bundle)
    print(bundle)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="plico-ios-") as directory:
        build(Path(directory))
