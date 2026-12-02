import { expect, test } from "bun:test";
import { mountPreview, type Screenshot } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

function frames(reduced: boolean, down = false) {
  const ui = mountPreview("numeric-text--formatted");
  ui.resize(360, 190);
  ui.setReducedMotion(reduced);
  if (down) {
    ui.setNumericValue("Delay", 130);
    ui.advance(200_000_000);
  }
  const start = ui.screenshot();
  const box = ui.control(target("label", down ? "130 ms" : "120 ms")).bounds;
  ui.setNumericValue("Delay", down ? 120 : 130);
  ui.advance(100_000_000);
  const middle = ui.screenshot();
  ui.advance(100_000_000);
  return { start, middle, end: ui.screenshot(), box };
}

test("only the changed digit rolls and reduced motion keeps both digits on the baseline", () => {
  const moving = frames(false), still = frames(true);
  const x = Math.round(moving.box.left), y = Math.round(moving.box.top);
  const height = Math.round(moving.box.bottom - y);
  const strip = (frame: Screenshot, left: number, width: number) => pixels(frame, x + left, y - 8, width, height + 16);
  for (const [left, width] of [[0, 15], [43, 50]] as const) {
    expect(strip(moving.middle, left, width)).toEqual(strip(moving.start, left, width));
    expect(strip(moving.middle, left, width)).toEqual(strip(moving.end, left, width));
  }
  // Swapping the old/new values and direction yields the same halfway pose.
  expect(strip(frames(false, true).middle, 17, 21)).toEqual(strip(moving.middle, 17, 21));
  const inkRange = (frame: Screenshot) => {
    const bg = pixels(frame, x - 4, y, 1);
    const ys: number[] = [];
    for (let row = y - 10; row < y + height + 10; row++) {
      const band = pixels(frame, x + 20, row, 16);
      if (band.some((c,i) => i % 4 < 3 && Math.abs(c - bg[i % 4]!) > 28)) ys.push(row);
    }
    expect(ys.length).toBeGreaterThan(0);
    return [Math.min(...ys), Math.max(...ys)] as const;
  };
  const [top, bottom] = inkRange(still.middle);
  expect(inkRange(moving.middle)[0]).toBeLessThan(top - 6);
  expect(inkRange(moving.middle)[1]).toBeGreaterThan(bottom + 6);
  expect(strip(still.middle, 18, 18)).not.toEqual(strip(still.start, 18, 18));
  expect(strip(still.middle, 18, 18)).not.toEqual(strip(still.end, 18, 18));
});
