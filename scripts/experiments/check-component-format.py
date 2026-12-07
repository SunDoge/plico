#!/usr/bin/env python3
"""Exercise Tree's formatter fixtures and the same file check used in CI."""
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
subprocess.run(
    ["cargo", "test", "--locked", "--profile", "ci", "-p", "plico-cli", "formatting"],
    cwd=ROOT, check=True,
)
subprocess.run(
    ["cargo", "run", "--locked", "--profile", "ci", "-p", "plico-cli", "--", "fmt", "--check"],
    cwd=ROOT, check=True,
)
