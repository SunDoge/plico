#!/usr/bin/env python3
"""Guard against introducing new v1 UiContext / #[component] usage in applications and examples.

Only explicitly listed legacy files are allowed to reference v1
declaration APIs while they are being migrated to `plico-tree`.
"""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
PATTERNS = [
    re.compile(r"\bUiContext\b"),
    re.compile(r"#\[\s*component\s*\]"),
    re.compile(r"\bplico::prelude\b"),
]

ALLOWLIST = ROOT / "scripts/legacy-v1-files.txt"


def legacy_paths() -> set[str]:
    return {
        entry
        for line in ALLOWLIST.read_text(encoding="utf-8").splitlines()
        if (entry := line.strip()) and not entry.startswith("#")
    }


def main() -> int:
    violations: list[tuple[str, str]] = []
    allowed = legacy_paths()
    remaining = set()
    clean_count = 0

    roots = [ROOT / "apps", ROOT / "examples", *ROOT.glob("crates/*/examples")]
    for root in sorted(roots):
        for path in sorted(root.rglob("*.rs")):
            rel = path.relative_to(ROOT).as_posix()
            text = path.read_text(encoding="utf-8")
            hit = next((p.pattern for p in PATTERNS if p.search(text)), None)
            if hit is None:
                clean_count += 1
            elif rel in allowed:
                remaining.add(rel)
            else:
                violations.append((rel, hit))

    if violations:
        print("Legacy v1 UI API usage found outside allowlist:", file=sys.stderr)
        for rel, pat in violations:
            print(f"  {rel} (matched {pat})", file=sys.stderr)
        return 1

    if stale := allowed - remaining:
        print("Remove migrated or deleted paths from scripts/legacy-v1-files.txt:", file=sys.stderr)
        for path in sorted(stale):
            print(f"  {path}", file=sys.stderr)
        return 1

    print(
        f"Legacy v1 guard holds: {clean_count} app/example sources clean, "
        f"{len(remaining)} allowlisted legacy files remaining"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
