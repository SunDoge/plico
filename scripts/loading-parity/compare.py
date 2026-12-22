#!/usr/bin/env python3
"""Compare the MyGO Tester and Gallery Tyle GPU host at 0 and 300 ms.

Run with uv run --with pillow --with numpy scripts/loading-parity/compare.py --mygo <checkout>.
All captures, per-indicator metrics, and difference maps
are written under reports or the requested output directory.
"""

import argparse
import csv
import json
import os
import shutil
import subprocess
from collections import Counter
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REFERENCE = "2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc"


def run_captures(mygo, directory, scale):
    reference = directory / "ref"
    capture = directory / "plico"
    reference.mkdir(parents=True, exist_ok=True)
    capture.mkdir(parents=True, exist_ok=True)
    probe = directory / "reference.go"
    shutil.copyfile(HERE / "reference.go.txt", probe)
    subprocess.run(["go", "run", probe, reference, str(scale)], cwd=mygo, check=True)
    subprocess.run(
        ["cargo", "run", "--locked", "--profile", "ci", "-p", "gallery-tyle-tests", "--features", "gpu-tests"],
        cwd=ROOT, check=True,
        env={**os.environ, "GALLERY_RECIPE": str(HERE / "capture.tyl"),
             "GALLERY_OUTPUT": str(capture.resolve()), "GALLERY_SCALE": str(scale)},
    )


def downsample(image, scale):
    return image.reshape(64, scale, 64, scale).mean(axis=(1, 3))


def smooth(image):
    for axis in [0, 1]:
        image = (np.roll(image, 1, axis) + 2 * image + np.roll(image, -1, axis)) / 4
    return image


def discrepancy(a, b):
    return float(np.abs(a - b).sum() / max(np.maximum(a, b).sum(), 1e-6))


def semantic_crop(frame, bounds, scale):
    l, t, r, b = (bounds[key] for key in ("left", "top", "right", "bottom"))
    x = round(((l + r) / 2 - 32) * scale)
    y = round(((t + b) / 2 - 32) * scale)
    pixels = np.asarray(
        frame.crop((x, y, x + 64 * scale, y + 64 * scale)), dtype=np.float32
    )
    top, bottom = round(t * scale - y), round(b * scale - y)
    return pixels, top, bottom


def ink_images(directory, scale):
    controls = json.loads((directory / "plico/bounds.json").read_text())
    result = {}
    calibration = []
    for phase in (0, 1):
        with Image.open(directory / f"plico/gallery-{phase}.png") as png:
            frame = png.convert("RGB")
        # Blocks has nine flat areas with opaque fills. Its two most frequent colors
        # are the theme background and foreground, including when it changes theme.
        block = next(c["bounds"] for c in controls if c["label"] == "Blocks")
        data, top, bottom = semantic_crop(frame, block, scale)
        palette = Counter(
            map(tuple, data[top:bottom].reshape(-1, 3).astype(int).tolist())
        )
        bg, fg = (np.array(rgb, dtype=np.float32) for rgb, _ in palette.most_common(2))
        calibration.append(
            {"phase": phase, "background": bg.tolist(), "foreground": fg.tolist()}
        )
        for control in controls:
            name, box = control["label"], control["bounds"]
            pixels, top, bottom = semantic_crop(frame, box, scale)
            ink = np.clip(((pixels - bg) @ (fg - bg)) / np.dot(fg - bg, fg - bg), 0, 1)
            # Labels below the measured bounds belong to the preview, not the indicator.
            ink[: top - 2 * scale] = 0
            ink[bottom + 2 * scale :] = 0
            with Image.open(directory / f"ref/{name}-{phase}.png") as png:
                reference = 1 - np.asarray(png.convert("L"), dtype=np.float32) / 255
            if reference.shape != ink.shape:
                raise ValueError(f"unexpected resolution for {name} at {scale}x")
            result[name, phase, box["top"]] = reference, ink
    return result, calibration


def row_shifts(samples, scale):
    # Allow layout rounding only. Every indicator and both phases on a row share
    # one physical-pixel translation; an individual shape cannot hide a bad pivot.
    shifts = {}
    for y in sorted({row for _, _, row in samples}):
        # Quarter-resolution registration at 4x avoids blurring at final comparison.
        batch = [
            (smooth(downsample(a, scale)), b)
            for (_, _, row), (a, b) in samples.items()
            if row == y
        ]
        radius = round(1.5 * scale)

        def score(offset, samples=batch):
            return np.median(
                [
                    discrepancy(
                        a, smooth(downsample(np.roll(b, offset, axis=(0, 1)), scale))
                    )
                    for a, b in samples
                ]
            )

        offsets = [
            (dy, dx)
            for dy in range(-radius, radius + 1)
            for dx in range(-radius, radius + 1)
        ]
        shifts[y] = min(offsets, key=score)
    return shifts


def compare(directory, scale):
    samples, calibration = ink_images(directory, scale)
    offsets = row_shifts(samples, scale)
    print(
        f"{scale}x calibration {calibration}; row offsets in physical pixels (dy, dx) {offsets}"
    )
    results = []
    # Adjacent cells show the same indicator's first and second pose.
    montage = Image.new("RGB", (6 * 128, 10 * 84), "white")
    labels = ImageDraw.Draw(montage)
    for i, ((name, phase, y), (a, b)) in enumerate(samples.items()):
        ref = downsample(a, scale)
        raw = downsample(b, scale)
        actual = downsample(np.roll(b, offsets[y], axis=(0, 1)), scale)
        neighbors = np.stack(
            [
                np.roll(ref, (dy, dx), axis=(0, 1))
                for dy in (-1, 0, 1)
                for dx in (-1, 0, 1)
            ]
        )
        interior = (neighbors.max(0) - neighbors.min(0) < 0.015) & (ref > 0.05)
        diff = np.abs(actual - ref)
        union = np.maximum(ref, actual)
        rgb = np.stack((1 - actual, 1 - union, 1 - ref), axis=-1)
        cell = 2 * (i % 29) + phase
        x, cell_y = (cell % 6) * 128, (cell // 6) * 84
        montage.paste(
            Image.fromarray(np.uint8(np.clip(rgb * 255, 0, 255))), (x + 32, cell_y)
        )
        labels.text((x + 4, cell_y + 64), f"{name} {phase * 300}ms", fill="black")
        results.append(
            {
                "name": name,
                "ms": phase * 300,
                "scale": scale,
                "dy": offsets[y][0],
                "dx": offsets[y][1],
                "raw": discrepancy(ref, raw),
                "aligned": discrepancy(ref, actual),
                "smoothed": discrepancy(smooth(ref), smooth(actual)),
                "ink_mass_error": float((actual.sum() - ref.sum()) / ref.sum()),
                "interior_pixels": int(interior.sum()),
                "interior_mean_error": float(diff[interior].mean())
                if interior.any()
                else None,
            }
        )
    montage.save(directory / "overlays.png")
    with (directory / "metrics.csv").open("w") as out:
        writer = csv.DictWriter(out, fieldnames=results[0].keys())
        writer.writeheader()
        writer.writerows(results)
    audit = {
        "calibration": calibration,
        "physical_row_offsets_dy_dx": offsets,
        "median_smoothed": float(np.median([r["smoothed"] for r in results])),
        "maximum_smoothed": max(r["smoothed"] for r in results),
    }
    (directory / "summary.json").write_text(json.dumps(audit, indent=2) + "\n")
    worst = max(results, key=lambda r: r["smoothed"])
    print(
        f"{scale}x: {len(results)} frames, worst smoothed relative ink error {worst['smoothed']:.2%} ({worst['name']} at {worst['ms']} ms)"
    )
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--mygo", type=Path, help="local MyGO source checkout (needed to capture)"
    )
    parser.add_argument(
        "--reference-revision", default=REFERENCE, help="expected full MyGO commit SHA"
    )
    parser.add_argument("--output", type=Path, default=ROOT / "reports/loading-parity")
    parser.add_argument(
        "--reuse",
        action="store_true",
        help="compare files already captured under output",
    )
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    metadata = args.output / "revisions.json"
    if args.reuse:
        revisions = json.loads(metadata.read_text())
    else:
        if args.mygo is None:
            parser.error("--mygo <checkout> is required for a new capture")
        revisions = {
            name: subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=repo, text=True
            ).strip()
            for name, repo in (("MyGO", args.mygo), ("Plico", ROOT))
        }
        revisions["MyGO_tracked_changes"] = subprocess.check_output(
            ["git", "status", "--short", "--untracked-files=no"],
            cwd=args.mygo,
            text=True,
        ).splitlines()
    if revisions["MyGO"] != args.reference_revision:
        parser.error(
            f"MyGO {revisions['MyGO']} differs from the selected reference {args.reference_revision}"
        )
    print(f"MyGO {revisions['MyGO']} / Plico {revisions['Plico']}")
    if revisions.get("MyGO_tracked_changes"):
        print(
            "Reference checkout has tracked changes:",
            *revisions["MyGO_tracked_changes"],
            sep="\n",
        )
    if not args.reuse:
        metadata.write_text(json.dumps(revisions, indent=2) + "\n")
    for scale in (1, 4):
        directory = args.output.resolve() / str(scale)
        if not args.reuse:
            run_captures(args.mygo, directory, scale)
        compare(directory, scale)


if __name__ == "__main__":
    main()
