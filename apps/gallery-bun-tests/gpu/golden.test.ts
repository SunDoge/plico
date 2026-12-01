import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mountPreview } from "../generated";

test("the skeleton matches the captured reference at the initial virtual time", () => {
  const ui = mountPreview("skeleton");
  ui.resize(280, 120);
  ui.matchGolden(join(import.meta.dir, "references", "skeleton.png"), { channel: 2, perMille: 1 });
});

test("a changed frame leaves the baseline intact and writes the actual frame", () => {
  const dir = mkdtempSync(join(tmpdir(), "plico-golden-"));
  try {
    const path = join(dir, "nested", "switch.png");
    const ui = mountPreview("checkbox");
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
