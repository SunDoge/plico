#!/usr/bin/env python3
"""Keep the Tree runtime headless and its application contracts transport-independent."""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
violations = []

# Tree examples and integration tests may use the desktop host.
packages = subprocess.check_output(
    ["cargo", "tree", "--locked", "-p", "plico-tree", "-e", "normal,build",
     "--prefix", "none", "--format", "{p}"],
    cwd=ROOT, text=True,
)
host_packages = {"gallery", "plico-app-host", "plico-desktop", "plico-shell", "plico-wgpu", "wgpu", "winit"}
resolved = {line.split()[0] for line in packages.splitlines() if line.strip()}
if "plico-text" in resolved:
    violations.append("Tree must use plico-text-core so native shaping can compile in parallel")
for name in sorted(host_packages & resolved):
    violations.append(f"plico-tree production code depends on {name}; keep the host outside the runtime")

# Static applications and services stay independent of the split-host protocol.
for file, trait_name in (
    ("crates/plico-tree/src/source.rs", "TreeView"),
    ("crates/plico-app-host/src/lib.rs", "TreeServiceApp"),
    ("crates/plico-app-host/src/services.rs", "HostService"),
):
    trait = re.search(
        rf"^pub trait {trait_name}\s*(?P<bounds>[^{{]*)\{{(?P<body>.*?)^\}}",
        (ROOT / file).read_text(),
        re.MULTILINE | re.DOTALL,
    )
    if trait is None:
        violations.append(f"{file}: missing public {trait_name} trait")
        continue

    contract = trait.group("bounds") + trait.group("body")
    if re.search(
        r"\b(?:serde_json|Serialize|DeserializeOwned|set_services|take_service_commands)\b",
        contract,
    ):
        violations.append(f"{file}: static {trait_name} must stay independent of split-host transport")
    if trait_name == "TreeServiceApp" and re.search(r"\bDefault\b", trait.group("bounds")):
        violations.append(f"{file}: TreeServiceApp must not require Default")

if violations:
    sys.exit(
        "Runtime/API boundary failed:\n  " + "\n  ".join(violations)
    )

print("Runtime boundary holds: headless Tree and static application lifecycle APIs")
