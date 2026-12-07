import { expect, test } from "bun:test";
import { mountRetainedPreview, type Screenshot } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

function frames(reduced: boolean, down = false) {
  const ui = mountRetainedPreview("numeric-text--formatted");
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
  // The halfway poses match. Reversing the blend order can round a
  // composited channel one level differently on software Vulkan.
  const forward = strip(moving.middle, 17, 21);
  const backward = strip(frames(false, true).middle, 17, 21);
  const largestChannelDelta = backward.reduce(
    (largest, value, index) => Math.max(largest, Math.abs(value - forward[index]!)),
    0,
  );
  expect(largestChannelDelta).toBeLessThanOrEqual(1);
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

test("check strokes reveal progressively and a hovered tile lifts six logical pixels", () => {
  const ui = mountRetainedPreview("numeric-text");
  ui.resize(420, 240);
  const check = target("checkbox", "Task completed");
  const {left, top} = ui.control(check).bounds;
  const sampleMark = () => pixels(ui.screenshot(), Math.round(left + 5), Math.round(top + 5), 26, 26);
  const blank = sampleMark();
  const changed = (data: Uint8Array) => data.filter((value, i) => Math.abs(value - blank[i]!) > 20).length;
  ui.click(check);
  ui.movePointer(0, 0);
  ui.advance(45_000_000);
  const partial = changed(sampleMark());
  ui.advance(1_500_000_000);
  const full = changed(sampleMark());
  expect(partial).toBeGreaterThan(0);
  expect(partial).toBeLessThan(full);
  ui.click(check);
  ui.movePointer(0, 0);
  ui.advance(1_500_000_000);
  expect(sampleMark()).toEqual(blank);

  const tile = () => {
    const {rgba, width} = ui.screenshot();
    let minX = width, minY = Infinity, maxX = -1, maxY = -1;
    for (let i = 0; i < rgba.length; i += 4) {
      if (rgba[i] !== 37 || rgba[i+1] !== 99 || rgba[i+2] !== 235) continue;
      const x = i / 4 % width, y = Math.floor(i / 4 / width);
      minX = Math.min(x, minX); maxX = Math.max(x, maxX);
      minY = Math.min(y, minY); maxY = Math.max(y, maxY);
    }
    expect(maxX).toBeGreaterThan(minX);
    return { x: (minX + maxX) / 2, y: (minY + maxY) / 2, width: maxX - minX + 1 };
  };
  const rest = tile();
  ui.movePointer(rest.x, rest.y);
  ui.advance(1_500_000_000);
  const raised = tile();
  expect(raised.y).toBeCloseTo(rest.y - 6, 0);
  expect(raised.width).toBeGreaterThan(rest.width);
  ui.movePointer(0, 0);
  ui.advance(1_500_000_000);
  expect(tile()).toEqual(rest);
});
