import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { heightOf, widthOf } from "../support/geometry";

test("the loading family wraps on a narrow preview and retains its indicators when resized", () => {
  const ui = mountRetainedPreview("loading-indicators");
  ui.resize(420, 920);
  const narrow = ui.controls("progressbar");
  expect(narrow).toHaveLength(29);
  for (const item of narrow) {
    expect(item.numericValue).toBeUndefined();
    expect(item.bounds.left).toBeGreaterThanOrEqual(0);
    expect(item.bounds.right).toBeLessThanOrEqual(420);
    expect(heightOf(item)).toBeCloseTo(40);
    const aspect = item.label === "Bouncing dots" ? 1.15 : item.label === "Linear dots" ? 0.9375 : 1;
    // Host accessibility bounds snap fractional endpoints to pixels.
    expect(Math.abs(widthOf(item) - 40 * aspect)).toBeLessThanOrEqual(0.5);
  }
  ui.resize(1000, 920);
  const wide = ui.controls("progressbar");
  expect(wide.map(node => node.id)).toEqual(narrow.map(node => node.id));
  expect(new Set(wide.map(node => node.bounds.top)).size)
    .toBeLessThan(new Set(narrow.map(node => node.bounds.top)).size);
});
