#!/usr/bin/env python3
"""Check optional widget bindings in independent native Linux release binaries."""
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# One lightweight program catches leaks from any of the shared implementations.
# Positive controls prevent missing/renamed symbols from passing silently.
CASES = {
    "plain": """
        button("Save").show(ui);
        tag("Label").show(ui);
        avatar("Robin Chen").show(ui);
        plico_tree::widgets::sidebar_entry("Inbox", false).show(ui);
        m3::button("Save").show(ui);
        m3::switch("Active", &mut true).show(ui);
    """,
    "remove": 'tag("Label").removable().show(ui);',
    "check": 'm3::checkbox("Active", &mut true).show(ui);',
    "photo": 'avatar("Robin Chen").image(&plico::ImageAsset::new(b"")).show(ui);',
}


def libraries():
    build = subprocess.run(
        ["cargo", "build", "--locked", "--release", "--lib", "-p", "plico-material",
         "--message-format=json-render-diagnostics"],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True,
    )
    paths = {}
    directories = set()
    for line in build.stdout.splitlines():
        msg = json.loads(line)
        if msg["reason"] != "compiler-artifact":
            continue
        name = msg["target"]["name"]
        for path in map(Path, msg["filenames"]):
            if path.suffix in (".rlib", ".so"):
                directories.add(path.parent)
            if name in ("plico", "plico_tree", "plico_material") and path.suffix == ".rlib":
                paths[name] = path
    return paths, directories


def main():
    libs, directories = libraries()
    flags = []
    for directory in sorted(directories):
        flags += ["-L", f"dependency={directory}"]
    for name, path in libs.items():
        flags += ["--extern", f"{name}={path}"]
    with tempfile.TemporaryDirectory() as directory:
        for name, body in CASES.items():
            binary = Path(directory) / name
            source = f"""
                use plico_tree::prelude::*;
                use plico_material as m3;
                fn main() {{
                    let mut tree = plico_tree::Tree::new();
                    tree.declare(|ui| {{ {body} }});
                    std::hint::black_box(tree);
                }}
            """
            subprocess.run(
                ["rustc", "--edition=2024", "-O", *flags, "-", "-o", binary],
                cwd=ROOT, input=source, text=True, check=True,
            )
            symbols = subprocess.check_output(["nm", "-C", "--defined-only", binary], text=True)
            svg = "usvg::parser::filter::collect_children" in symbols
            raster = "image_webp::vp8::Vp8Decoder" in symbols
            print(f"{name}: svg={svg} webp={raster}")
            if svg != (name in ("remove", "check")) or (not svg and raster != (name == "photo")):
                raise SystemExit(f"Unexpected decoder linkage in {name}")


if __name__ == "__main__":
    main()
