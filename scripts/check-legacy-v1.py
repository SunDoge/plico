#!/usr/bin/env python3
"""Guard against introducing new v1 UiContext / #[component] usage in apps/ and examples/.

Only the explicitly listed legacy directories/files are allowed to reference v1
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

# Shrinking allowlist of remaining v1 targets. Remove each entry once migrated.
ALLOWLIST_PREFIXES = (
    "apps/gallery/",
    "apps/gallery-bun-tests/",
    "apps/framebank/",
    "apps/web-demo/",          # WASM split-host protocol (retained separately)
    "apps/android-counter/",   # Android-only target
    "apps/lvgl-esp32p4/",      # Embedded ESP32 target
    "examples/web_view.rs",
    "examples/mygo_style_probe.rs",
)


def is_allowed(rel: str) -> bool:
    return any(rel == prefix or rel.startswith(prefix) for prefix in ALLOWLIST_PREFIXES)


def main() -> int:
    violations: list[tuple[str, str]] = []
    legacy_count = 0
    clean_count = 0

    for base in ("apps", "examples"):
        base_dir = ROOT / base
        if not base_dir.exists():
            continue
        for path in sorted(base_dir.rglob("*.rs")):
            rel = path.relative_to(ROOT).as_posix()
            text = path.read_text(encoding="utf-8", errors="ignore")
            hit = next((p.pattern for p in PATTERNS if p.search(text)), None)
            if hit is None:
                clean_count += 1
                continue
            if is_allowed(rel):
                legacy_count += 1
            else:
                violations.append((rel, hit))

    if violations:
        print("Legacy v1 UI API usage found outside allowlist:", file=sys.stderr)
        for rel, pat in violations:
            print(f"  {rel} (matched {pat})", file=sys.stderr)
        return 1

    print(
        f"Legacy v1 guard holds: {clean_count} app/example sources clean, "
        f"{legacy_count} allowlisted legacy files remaining"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
