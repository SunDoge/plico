import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { target } from "../tests/fixtures";

test("only the held range thumb changes its face", () => {
  const ui = mountPreview("slider--range");
  const low = centerOf(ui.control(target("slider", "Price minimum")));
  const high = centerOf(ui.control(target("slider", "Price maximum")));
  const sample = ([cx, cy]: [number, number]) => {
    const { rgba, width } = ui.screenshot();
    // Cross the knob face above the track, leaving the underlying fill out.
    const start = (Math.floor(cy - 4) * width + Math.floor(cx) - 8) * 4;
    return rgba.slice(start, start + 16 * 4);
  };
  const restingLow = sample(low);
  const restingHigh = sample(high);
  ui.pressAt(...high);
  ui.advance(300_000_000);
  expect(sample(low)).toEqual(restingLow);
  expect(sample(high)).not.toEqual(restingHigh);
  ui.releaseAt(...high);
}, 15_000);

test("coincident range thumbs show the held face before movement selects an endpoint", () => {
  const ui = mountPreview("slider--stepped-range");
  const [cx, cy] = centerOf(ui.control(target("slider", "Price maximum")));
  const sample = () => {
    const { rgba, width } = ui.screenshot();
    const x = Math.floor(cx) - 18;
    const y = Math.floor(cy) - 12;
    return Array.from({ length: 25 }, (_, i) => {
      const start = ((y + i) * width + x) * 4;
      return rgba.slice(start, start + 36 * 4);
    });
  };
  const before = sample();
  ui.pressAt(cx, cy);
  ui.advance(300_000_000);
  expect(sample()).not.toEqual(before);
  ui.releaseAt(cx, cy);
  ui.advance(300_000_000);
  expect(sample()).toEqual(before);
}, 15_000);
