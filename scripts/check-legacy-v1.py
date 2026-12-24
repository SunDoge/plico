#!/usr/bin/env python3
"""Keep application, desktop test, example, and benchmark declarations on the retained UI API."""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
LEGACY_REFERENCES = [
    re.compile(r"\bUiContext\b"),
    # The old scope API takes a closure. A zero-argument component()
    # factory (such as ScriptPanel) returns a retained builder for .show(ui).
    re.compile(r"\.\s*component\s*\((?!\s*\))"),
    re.compile(r"\bplico::prelude\b"),
    re.compile(r"\bplico_dev::"),
    re.compile(r"\bplico::Engine\b|\buse\s+plico::\{[^}]*\bEngine\b"),
    re.compile(r"\bplico_runtime::(?:HostView|Source)\b|\buse\s+plico_runtime::\{[^}]*\b(?:HostView|Source)\b"),
    re.compile(r"\.\s*(?:frame_declarations|declare_until_settled(?:_with)?)\s*\("),
]


def main() -> int:
    roots = [
        ROOT / "apps", ROOT / "examples", ROOT / "crates/plico-desktop/tests",
        *ROOT.glob("crates/*/examples"), *ROOT.glob("benchmarks/*/src"),
    ]
    for name in ("plico-runtime", "plico-fltk", "plico-dev"):
        if (ROOT / "crates" / name / "Cargo.toml").is_file():
            print(f"{name}: removed package must stay out of the workspace", file=sys.stderr)
            return 1
    checked = 0
    failed = False
    for root in sorted(roots):
        for path in sorted(root.rglob("*.rs")):
            checked += 1
            source = path.read_text(encoding="utf-8")
            for reference in LEGACY_REFERENCES:
                hit = reference.search(source)
                if hit:
                    rel = path.relative_to(ROOT)
                    line = source.count("\n", 0, hit.start()) + 1
                    print(f"{rel}:{line}: legacy UI declaration API", file=sys.stderr)
                    failed = True
                    break
    if failed:
        return 1
    print(f"Retained UI guard holds for {checked} application, desktop test, example, and benchmark sources")
    return 0


if __name__ == "__main__":
    sys.exit(main())
