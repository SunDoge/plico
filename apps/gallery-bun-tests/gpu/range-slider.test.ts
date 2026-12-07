import { expect, test } from "bun:test";
import { pixels } from "../support/pixels";
import { mountPreview, mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { target } from "../tests/fixtures";

test("only the held range thumb changes its face", () => {
  const ui = mountRetainedPreview("slider--range");
  const low = centerOf(ui.control(target("slider", "Price minimum")));
  const high = centerOf(ui.control(target("slider", "Price maximum")));
  const sample = ([cx, cy]: [number, number]) => {
    // Cross the knob face above the track, leaving the underlying fill out.
    return pixels(ui.screenshot(), Math.floor(cx) - 8, Math.floor(cy - 4), 16);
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
    const x = Math.floor(cx) - 18;
    const y = Math.floor(cy) - 12;
    return pixels(ui.screenshot(), x, y, 36, 25);
  };
  const before = sample();
  ui.pressAt(cx, cy);
  ui.advance(300_000_000);
  expect(sample()).not.toEqual(before);
  ui.releaseAt(cx, cy);
  ui.advance(300_000_000);
  expect(sample()).toEqual(before);
}, 15_000);
