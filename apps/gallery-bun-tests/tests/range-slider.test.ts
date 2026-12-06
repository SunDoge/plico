import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf, widthOf } from "../support/geometry";
import { target } from "./fixtures";

const low = target("slider", "Price minimum");
const high = target("slider", "Price maximum");

for (const variant of ["range", "stepped-range"]) {
  test.each([
    { at: 100, to: 60 },
    { at: 0, to: 40 },
    { at: 50, to: 20 },
    { at: 50, to: 80 },
  ])(variant + " unfolds coincident thumbs from $at to $to", ({ at, to }) => {
    const ui = mountRetainedPreview("slider--" + variant);
    // Reach the meeting point without attempting to cross the other thumb.
    if (at === 100) ui.setNumericValue(high.label, at);
    ui.setNumericValue(low.label, at);
    ui.setNumericValue(high.label, at);
    const bounds = ui.control(target("group", "Price")).bounds;
    const knob = ui.control(high);
    const [x, y] = centerOf(knob);
    const travel = widthOf(bounds) - widthOf(knob);
    const end = x + (to - at) / 100 * travel;
    ui.pressAt(x, y);
    expect(ui.control(low).numericValue).toBe(at);
    expect(ui.control(high).numericValue).toBe(at);
    ui.movePointer((end + x) / 2, y);
    ui.releaseAt(end, y);
    expect(ui.control(low).numericValue).toBeCloseTo(Math.min(to, at));
    expect(ui.control(high).numericValue).toBeCloseTo(Math.max(to, at));
    expect(ui.control(to > at ? high : low).focused).toBe(true);
  });
}

test("a stepped grab off center waits for a full snap and keeps the chosen thumb on reversal", () => {
  const ui = mountRetainedPreview("slider--stepped-range");
  const thumb = ui.control(high);
  const [x, y] = centerOf(thumb);
  const offset = widthOf(thumb) / 4;
  ui.pressAt(x + offset, y);
  ui.movePointer(x + offset - 2, y);
  expect(ui.control(low).numericValue).toBe(50);
  expect(ui.control(high).numericValue).toBe(50);
  ui.movePointer(x + 48, y);
  expect(ui.control(high).numericValue).toBeGreaterThan(50);
  ui.releaseAt(x - 48, y);
  expect(ui.control(low).numericValue).toBe(50);
  expect(ui.control(high).numericValue).toBe(50);
});

test("a track press away from coincident thumbs moves the nearest endpoint immediately", () => {
  const ui = mountRetainedPreview("slider--stepped-range");
  const [x, y] = centerOf(ui.control(high));
  ui.pressAt(x - 50, y);
  expect(ui.control(low).numericValue).toBeLessThan(50);
  expect(ui.control(high).numericValue).toBe(50);
  ui.releaseAt(x - 50, y);
});

test("range handles reserve arrows and bounds for the focused endpoint", () => {
  const ui = mountRetainedPreview("slider--range");
  ui.key("Tab");
  expect(ui.control(low).focused).toBe(true);
  ui.key("PageUp");
  ui.key("ArrowRight", ["shift"]);
  expect(ui.control(low).numericValue).toBe(20);
  ui.key("ArrowRight");
  expect(ui.control(low).numericValue).toBe(21);
  ui.key("End");
  expect(ui.control(low).numericValue).toBe(75);
  ui.key("Tab");
  expect(ui.control(high).focused).toBe(true);
  ui.key("PageDown");
  ui.key("ArrowUp", ["alt"]);
  ui.key("Home");
  expect(ui.control(high).numericValue).toBe(75);
  ui.key("End");
  expect(ui.control(high).numericValue).toBe(100);
});

test.each([
  { slug: "slider", page: 10 },
  { slug: "slider--stepped", page: 20 },
])("ordinary $slug keeps page steps of at least one tick", ({ slug, page }) => {
  const ui = mountRetainedPreview(slug);
  const volume = target("slider", "Volume");
  ui.key("Tab");
  ui.key("PageUp");
  expect(ui.control(volume).numericValue).toBe(40 + page);
  ui.key("PageDown");
  expect(ui.control(volume).numericValue).toBe(40);
});
