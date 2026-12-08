#!/usr/bin/env python3
"""Compile the owned Tree example and check compiler diagnostics for invalid declarations."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]

NEGATIVE = [
    ("mount outside a component declaration", "fn invalid(ui: &mut Ui<'_>) { ui.component(component_view(|_| ())); }", ["E0599"]),
    ("retired double semicolon", '#[component]\nfn invalid(ui: &mut Ui<\'_>) { column(ui);; { text(ui, "old"); } }', ["E0061"]),
    ("retired operator children", 'fn invalid(_ui: &mut Ui<\'_>) { column() + |_: &mut Ui<\'_>| {}; }', ["E0369"]),
    ("wrong closure arity", "fn invalid(ui: &mut Ui<'_>) { column().show(ui, || {}); }", ["E0593"]),
    ("borrow outer context", 'fn invalid(ui: &mut Ui<\'_>) { column().show(ui, |_| { text("bad").show(ui); }); }', ["E0500", "E0501"]),
    ("builder consumed by show", "fn invalid(ui: &mut Ui<'_>) { column().show(ui, |_| {}).padding(16.); }", ["E0599"]),
    ("invalid widget argument", 'fn invalid(ui: &mut Ui<\'_>) { text("bad").font_size("large").show(ui); }', ["E0308"]),
    ("unused local diagnostic", '#[component]\nfn invalid(ui: &mut Ui<\'_>) { let unused_local = 42; text("still valid").show(ui); }', ["unused variable: `unused_local`"]),
    ("missing semicolon diagnostic", '#[component]\nfn invalid(ui: &mut Ui<\'_>) { text("First").show(ui) text("Second").show(ui); }', ["expected `;`", "found `text`"]),
]


def main():
    example = (ROOT / "crates/plico-tree/examples/owned_children.rs").read_text()
    cases = [
        ("owned children in a component", example, []),
        ("owned children in an ordinary function", example.replace("#[component]\n", "").replace(
            "ui.component(|ui: &mut Ui<'_>| settings(ui, self.expanded, &self.order, &mut self.count));",
            "settings(ui, self.expanded, &self.order, &mut self.count);",
        ), []),
    ]
    cases.extend(
        (name, "#![deny(unused_variables)]\nuse plico_tree::prelude::*;\n" + body + "\nfn main() {}\n", errors)
        for name, body, errors in NEGATIVE
    )

    results = []
    with tempfile.TemporaryDirectory(prefix="plico-tree-typing-") as directory:
        app = Path(directory)
        (app / "src").mkdir()
        manifest = app / "Cargo.toml"
        manifest.write_text(
            '[package]\nname = "plico-tree-typing-probe"\nversion = "0.0.0"\nedition = "2024"\n'
            "[workspace]\n[dependencies]\n"
            "plico-tree = { path = " + json.dumps(str(ROOT / "crates/plico-tree")) + " }\n"
        )
        env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target/tree-typing-probe"))
        for name, source, errors in cases:
            (app / "src/main.rs").write_text(source)
            run = subprocess.run(
                ["cargo", "check", "--offline", "--manifest-path", str(manifest)],
                cwd=ROOT, env=env, capture_output=True, text=True,
            )
            ok = (
                run.returncode == 0
                if not errors
                else run.returncode != 0 and any(error in run.stderr for error in errors)
            )
            results.append({"case": name, "passed": ok, "compiler_output": run.stderr})
            print(f"{name}: {'passed' if ok else 'failed'}", flush=True)

    report = ROOT / "reports/macros/component-compilation.json"
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps(results, indent=2) + "\n")
    assert all(result["passed"] for result in results), f"See {report}"


if __name__ == "__main__":
    main()
