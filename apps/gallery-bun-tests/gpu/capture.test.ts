import { expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { mountRetainedPreview } from "../generated";

test("offscreen pixels follow live input and the PNG uses physical dimensions", async () => {
  const ui = mountRetainedPreview("checkbox");
  const checkbox = { role: "checkbox", label: "Accept the terms" };
  ui.resize(280, 100);
  const before = ui.screenshot();
  expect(before.width).toBe(280);
  expect(before.height).toBe(100);
  expect(before.rgba.byteLength).toBe(280 * 100 * 4);
  expect(ui.control(checkbox).checked).toBe("off");

  ui.click(checkbox);
  ui.settle();
  expect(ui.control(checkbox).checked).toBe("on");
  const after = ui.screenshot();
  expect(Bun.hash(after.rgba)).not.toBe(Bun.hash(before.rgba));
  expect(ui.screenshot().rgba).toEqual(after.rgba);

  const directory = mkdtempSync(join(tmpdir(), "plico-screenshot-"));
  try {
    const pngPath = join(directory, "checked.png");
    const scaled = ui.screenshot({ scale: 1.5, pngPath });
    expect(scaled.width).toBe(420);
    expect(scaled.height).toBe(150);
    expect(scaled.rgba.byteLength).toBe(420 * 150 * 4);
    const png = await Bun.file(pngPath).bytes();
    expect(Array.from(png.subarray(0, 8))).toEqual([
      137, 80, 78, 71, 13, 10, 26, 10,
    ]);
    const header = new DataView(png.buffer, png.byteOffset, png.byteLength);
    expect(header.getUint32(16)).toBe(420);
    expect(header.getUint32(20)).toBe(150);
  } finally {
    rmSync(directory, { recursive: true });
  }
}, 15_000);
