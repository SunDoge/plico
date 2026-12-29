#!/usr/bin/env python3
"""Forward the historical Lucide flags to the workspace tasks."""
import argparse
import os
from pathlib import Path

parser = argparse.ArgumentParser()
mode = parser.add_mutually_exclusive_group()
mode.add_argument("--fetch", metavar="COMMIT")
mode.add_argument("--check", action="store_true")
args = parser.parse_args()
task = ["icons:check" if args.check else "icons:generate"]
if args.fetch is not None:
    task = ["icons:fetch", args.fetch]
os.execvp("mise", ["mise", "-C", str(Path(__file__).resolve().parents[1]), "run", *task])
