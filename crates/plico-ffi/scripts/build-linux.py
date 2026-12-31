"""Stage Plico's native ABI and its exact Rust linker requirements for C consumers."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

CRATE = Path(__file__).resolve().parents[1]
ROOT = CRATE.parents[1]


def build():
    command = [
        "cargo", "rustc", "--locked", "--release", "-p", "plico-ffi",
        "--message-format=json", "--", "--print=native-static-libs",
    ]
    artifacts = {}
    libraries = None
    with subprocess.Popen(command, cwd=ROOT, text=True, stdout=subprocess.PIPE) as cargo:
        for line in cargo.stdout:
            item = json.loads(line)
            if item["reason"] == "compiler-message":
                note = item["message"]
                if (item["target"]["name"] == "plico_ffi"
                        and note["message"].startswith("native-static-libs: ")):
                    libraries = note["message"].removeprefix("native-static-libs: ")
                elif note["level"] != "note":
                    print(note["rendered"], file=sys.stderr, end="")
            elif item["reason"] == "compiler-artifact" and item["target"]["name"] == "plico_ffi":
                artifacts = {Path(name).suffix: Path(name) for name in item["filenames"]}
        if cargo.wait():
            raise SystemExit(cargo.returncode)
    if not libraries or not {".a", ".so"} <= artifacts.keys():
        raise SystemExit("Expected a native Linux build producing .so, .a and native-static-libs")
    return artifacts, libraries


def stage():
    artifacts, libraries = build()
    sdk = artifacts[".so"].parents[1] / "plico-ffi"
    version = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version=1", "--no-deps"],
        cwd=ROOT, text=True,
    ))
    version = next(p["version"] for p in version["packages"] if p["name"] == "plico-ffi")
    # Replace files individually. A process using the previous .so can keep it mapped.
    with tempfile.TemporaryDirectory(dir=sdk.parent) as temp:
        stage = Path(temp)
        pc = stage / "lib/pkgconfig/plico-ffi.pc"
        pc.parent.mkdir(parents=True)
        for ext in [".so", ".a"]:
            shutil.copyfile(artifacts[ext], stage / "lib" / artifacts[ext].name)
        shutil.copytree(CRATE / "include", stage / "include")
        shutil.copytree(CRATE / "examples", stage / "examples", ignore=shutil.ignore_patterns("target"))
        shutil.copyfile(ROOT / "LICENSE", stage / "LICENSE")
        shutil.copyfile(CRATE / "README.md", stage / "README.md")
        pc.write_text(f"""prefix=${{pcfiledir}}/../..
libdir=${{prefix}}/lib
includedir=${{prefix}}/include
native_libs={libraries}

Name: plico-ffi
Description: Plico native layout, graphics and windows
Version: {version}
Cflags: -I${{includedir}}
Libs: -L${{libdir}} -lplico_ffi
Libs.private: ${{native_libs}}
""", encoding="utf-8")
        for path in stage.rglob("*"):
            if path.is_file():
                dest = sdk / path.relative_to(stage)
                dest.parent.mkdir(parents=True, exist_ok=True)
                path.replace(dest)
    print(sdk)


if __name__ == "__main__":
    if sys.platform != "linux":
        raise SystemExit("This SDK staging script targets Linux")
    stage()
