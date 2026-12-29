"""Build one Cargo batch per feature set and run its exact test executables."""

import json
import os
import platform
import subprocess
import sys

from cases import (
    DESKTOP,
    DESKTOP_FEATURES,
    DESKTOP_MEDIA,
    DESKTOP_MEDIA_FEATURES,
    GPU,
    GPU_MEDIA,
    GPU_MEDIA_FEATURES,
    UI,
)
from rust import CARGO_TEST, ROOT, TIMEOUT, run

GPU_MANIFEST = ROOT / "reports" / "tests" / f"gpu-{sys.platform}-{platform.machine()}.json"


def build(suite, features=(), *, no_defaults=False):
    command = [*CARGO_TEST, "--no-run", "--message-format=json"]
    for package in dict.fromkeys(c.package for c in suite):
        command.extend(["-p", package])
    for kind, name in dict.fromkeys(t for c in suite for t in c.targets):
        command.append(f"--{kind}")
        if kind != "lib":
            command.append(name)
    if no_defaults:
        command.append("--no-default-features")
    if features:
        command.extend(["--features", ",".join(features)])
    output = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, timeout=TIMEOUT, check=False)
    artifacts = {}
    for line in output.stdout.splitlines():
        if not line.startswith(b"{"):
            continue
        message = json.loads(line)
        if message["reason"] == "compiler-message":
            sys.stderr.write(message["message"].get("rendered") or "")
        if (
            message["reason"] != "compiler-artifact"
            or not message["profile"]["test"]
            or not message["executable"]
        ):
            continue
        target = message["target"]
        for kind in target["kind"]:
            if kind in ("lib", "rlib"):
                kind, name = "lib", "lib"
            elif kind in ("test", "example"):
                name = target["name"]
            else:
                continue
            # Match on the package manifest, not just the binary name.
            key = artifact_key(message["manifest_path"], kind, name)
            artifacts[key] = message["executable"]
    output.check_returncode()
    return artifacts


def artifact_key(manifest, kind, name):
    return f"{os.path.normcase(os.path.realpath(manifest))}:{kind}:{name}"


def execute(suite, artifacts, *, cached=False):
    for case in suite:
        directory = ROOT / "crates" / case.package
        if not directory.is_dir():
            directory = ROOT / "apps" / case.package
        for kind, name in case.targets:
            spec = artifact_key(directory / "Cargo.toml", kind, name)
            binary = artifacts.get(spec)
            if not binary or not os.path.isfile(binary):
                hint = " Run mise run build:gpu-tests." if cached else ""
                raise SystemExit(f"No test executable for {spec}.{hint}")
            print(f"Running {case.package} {kind} {name}", *case.args, flush=True)
            run([binary, *case.args], cwd=directory)


def desktop(include_gpu):
    suite = DESKTOP + GPU if include_gpu else DESKTOP
    execute(suite, build(suite, DESKTOP_FEATURES))
    if sys.platform == "linux":
        media = DESKTOP_MEDIA + GPU_MEDIA if include_gpu else DESKTOP_MEDIA
        features = DESKTOP_MEDIA_FEATURES + GPU_MEDIA_FEATURES if include_gpu else DESKTOP_MEDIA_FEATURES
        execute(media, build(media, features, no_defaults=True))


def gpu(build_only):
    suite = GPU + GPU_MEDIA if sys.platform == "linux" else GPU
    if build_only:
        GPU_MANIFEST.unlink(missing_ok=True)
        artifacts = build(suite, GPU_MEDIA_FEATURES if sys.platform == "linux" else ())
        GPU_MANIFEST.parent.mkdir(parents=True, exist_ok=True)
        temp = GPU_MANIFEST.with_suffix(f".{os.getpid()}.tmp")
        try:
            temp.write_text(json.dumps(artifacts), encoding="utf-8")
            temp.replace(GPU_MANIFEST)
        finally:
            temp.unlink(missing_ok=True)
    else:
        if not GPU_MANIFEST.is_file():
            raise SystemExit("Build the GPU tests with mise run build:gpu-tests first")
        execute(suite, json.loads(GPU_MANIFEST.read_text(encoding="utf-8")), cached=True)


if __name__ == "__main__":
    {
        "ui": lambda: execute(UI, build(UI)),
        "desktop": lambda: desktop(False),
        "native-ci": lambda: desktop(True),
        "build-gpu": lambda: gpu(True),
        "gpu": lambda: gpu(False),
    }[sys.argv[1]]()
