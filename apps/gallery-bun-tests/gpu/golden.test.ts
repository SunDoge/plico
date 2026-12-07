import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";

test("the skeleton matches the captured reference at the initial virtual time", () => {
  const ui = mountRetainedPreview("skeleton");
  ui.resize(280, 120);
  ui.matchGolden(join(import.meta.dir, "references", "skeleton.png"), { channel: 2, perMille: 1 });
});

test("the skeleton shimmers and becomes static when reduced motion is enabled", () => {
  const ui = mountRetainedPreview("skeleton");
  ui.resize(280, 120);
  const sample = () => pixels(ui.screenshot(), 140, 60, 1);
  const initial = sample();
  ui.advance(1_100_000_000);
  expect(sample()).not.toEqual(initial);

  ui.setReducedMotion(true);
  const stopped = sample();
  expect(stopped).toEqual(initial);
  ui.advance(350_000_000);
  expect(sample()).toEqual(stopped);
});

test("a changed frame leaves the baseline intact and writes the actual frame", () => {
  const dir = mkdtempSync(join(tmpdir(), "plico-golden-"));
  try {
    const path = join(dir, "nested", "switch.png");
    const ui = mountRetainedPreview("checkbox");
    ui.resize(280, 100);
    expect(() => ui.matchGolden(path)).toThrow("cannot load reference PNG");
    ui.writeGolden(path);
    ui.click({ role: "checkbox", label: "Accept the terms" });
    ui.settle();
    expect(() => ui.matchGolden(path)).toThrow("pixels differ");
    ui.matchGolden(join(dir, "nested", "switch.got.png"));
    expect(() => ui.matchGolden(path)).toThrow("pixels differ");
    ui.writeGolden(path);
    ui.matchGolden(path);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
