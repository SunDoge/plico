import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { radio, target } from "../tests/fixtures";

function capture(slug: string, before: string, after: string, reduced: boolean) {
  const ui = mountRetainedPreview(slug);
  ui.resize(300, 240);
  ui.setReducedMotion(reduced);
  const crop = (name: string) => {
    const frame = ui.screenshot();
    const { left, top, right, bottom } = ui.control(target("img", name)).bounds;
    return pixels(frame, left, top, right - left, bottom - top);
  };
  const start = crop(before);
  ui.click(radio(after));
  expect(ui.controls("img").map(control => control.label)).toEqual([after]);
  expect(crop(after)).toEqual(start);
  ui.advance(100_000_000);
  const middle = crop(after);
  ui.advance(1_500_000_000);
  const end = crop(after);
  expect(middle).not.toEqual(start);
  expect(middle).not.toEqual(end);
  expect(end).not.toEqual(start);
  return {middle, end};
}

test("symbols scale about their center while reduced motion preserves the full-size crossfade", () => {
  const normal = capture("icons--replacement", "Sun", "Moon", false);
  const reduced = capture("icons--replacement", "Sun", "Moon", true);
  const extent = (rgba: Uint8Array) => {
    const columns: number[] = [];
    for (let x = 0; x < 64; x++) {
      for (let y = 0; y < 64; y++) {
        if (Math.abs(rgba[4 * (64*y+x)]! - rgba[0]!) > 25) {
          columns.push(x);
          break;
        }
      }
    }
    return Math.max(...columns) - Math.min(...columns);
  };
  expect(extent(normal.middle)).toBeLessThan(extent(reduced.middle) - 4);
  expect(normal.end).toEqual(reduced.end);
});

test("raster replacements crossfade with identical geometry in both motion modes", () => {
  const normal = capture("image--crossfade", "Shore", "Ridge", false);
  const reduced = capture("image--crossfade", "Shore", "Ridge", true);
  expect(normal.middle).toEqual(reduced.middle);
  expect(normal.end).toEqual(reduced.end);
});
