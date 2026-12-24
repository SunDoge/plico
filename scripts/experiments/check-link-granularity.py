#!/usr/bin/env python3
"""Linux release probes for import scope, dispatch and retained SVG code."""
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
IMPORT = "use plico_tree::prelude::tag;"
SOURCE = """
#![allow(dead_code)]
use plico_tree::Ui;
use std::hint::black_box;
// MODULE
fn light(ui: &mut Ui<'_>) {
    // LOCAL
    tag("Label").show(ui);
}
fn heavy(ui: &mut Ui<'_>) {
    plico_tree::prelude::tag("Label").removable().show(ui);
}
struct Item;
trait Narrow { fn show(&self, ui: &mut Ui<'_>); }
trait Wide: Narrow { fn remove(&self, ui: &mut Ui<'_>) { heavy(ui); } }
impl Narrow for Item { fn show(&self, ui: &mut Ui<'_>) { light(ui); } }
impl Wide for Item {}
fn main() {
    // HARNESS
}
"""
DECLARE = """
    let mut tree = plico_tree::Tree::new();
    let stats = tree.declare(|ui| { BODY });
    assert!(stats.created > 0);
    black_box(tree);
"""
FRAME = """
    let frame = plico_tree::TreeTester::new(plico_tree::testing::TestView(|ui| { BODY }));
    assert!(!frame.scene.flattened().commands.is_empty());
    black_box(frame);
"""
# black_box prevents specialization of a known target at this call site.
CASES = {
    "module_use": "light(ui)",
    "local_use": "light(ui)",
    "static_match": "match false { true => heavy(ui), false => light(ui) }",
    "runtime_match": "match black_box(false) { true => heavy(ui), false => light(ui) }",
    "fn_pointer": "black_box(light as fn(&mut Ui<'_>))(ui)",
    "narrow_dyn": "black_box(&Item as &dyn Narrow).show(ui)",
    "wide_dyn": "black_box(&Item as &dyn Wide).show(ui)",
    "wide_known": "(&Item as &dyn Wide).show(ui)",
    "removable": "heavy(ui)",
    "frame_plain": "light(ui)",
    "frame_removable": "heavy(ui)",
}


def measure(binary, flags, name, body):
    scope = "// LOCAL" if name == "local_use" else "// MODULE"
    harness = FRAME if name.startswith("frame_") else DECLARE
    source = SOURCE.replace(scope, IMPORT).replace("// HARNESS", harness.replace("BODY", body))
    subprocess.run(
        ["rustc", "--edition=2024", "--crate-name", "link_probe", "-O",
         "-Ccodegen-units=1", *flags, "-", "-o", binary],
        cwd=ROOT, input=source, text=True, check=True,
    )
    subprocess.run([binary], check=True)
    symbols = subprocess.check_output(["nm", "-C", "--defined-only", binary], text=True)
    subprocess.run(["strip", binary], check=True)
    code = binary.with_suffix(".text")
    subprocess.run(["objcopy", "--dump-section", f".text={code}", binary, binary.with_suffix(".copy")],
                   check=True)
    return dict(stripped_bytes=binary.stat().st_size,
                svg="usvg::parser::filter::collect_children" in symbols,
                text_sha256=hashlib.sha256(code.read_bytes()).hexdigest())


def main():
    libs, dirs = runpy.run_path(str(ROOT / "scripts/check-widget-linkage.py"))["libraries"]()
    flags = [f"-Ldependency={d}" for d in sorted(dirs)]
    for name, path in libs.items():
        flags.extend(["--extern", f"{name}={path}"])
    results = {}
    with tempfile.TemporaryDirectory() as tmp:
        for name, body in CASES.items():
            row = measure(Path(tmp) / "probe", flags, name, body)
            results[name] = row
            print(name, row["stripped_bytes"], row["svg"], row["text_sha256"][:12], flush=True)
    report = ROOT / "reports/link-granularity.json"
    report.parent.mkdir(exist_ok=True)
    report.write_text(json.dumps(results, indent=2) + "\n")
    if results["module_use"]["svg"] or not results["removable"]["svg"]:
        raise SystemExit("SVG linkage controls failed")


if __name__ == "__main__":
    main()
