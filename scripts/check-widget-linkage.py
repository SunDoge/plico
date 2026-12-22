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
    "fixed": 'each(0..1000).item_height(32.).show(ui, |ui, _| { text("Row").show(ui); });',
    "animated": """
        each(0..1000).item_height(32.).animate_moves(plico::Animation::SMOOTH)
            .show(ui, |ui, _| { text("Row").show(ui); });
    """,
    "many": "\n".join(
        f'each(0..1000).item_height(32.).height({100+i}.).show(ui, |ui, _| {{ text("Row {i}").show(ui); }});'
        for i in range(16)
    ),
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
    results = {}
    with tempfile.TemporaryDirectory() as directory:
        for name, body in CASES.items():
            binary = Path(directory) / name
            source = f"""
                use plico_tree::prelude::*;
                #[allow(unused_imports)]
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
            animation = "::animate_channel" in symbols
            subprocess.run(["strip", binary], check=True)
            results[name] = dict(svg=svg, webp=raster, animation=animation,
                                 stripped_bytes=binary.stat().st_size)
            print(name, results[name])
            if svg != (name in ("remove", "check")) or raster != (name == "photo"):
                raise SystemExit(f"Unexpected decoder linkage in {name}")
            if name in ("fixed", "many", "animated") and animation != (name == "animated"):
                raise SystemExit(f"Unexpected animation linkage in {name}")

    # Measure within one build so compiler, standard library and linker costs cancel.
    growth = results["many"]["stripped_bytes"] - results["fixed"]["stripped_bytes"]
    report = ROOT / "reports" / "widget-linkage.json"
    report.parent.mkdir(exist_ok=True)
    report.write_text(json.dumps(results, indent=2) + "\n")
    if growth > 128 * 1024:
        raise SystemExit(f"15 extra each sites added {growth} bytes (budget 128 KiB)")


if __name__ == "__main__":
    main()
