import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { drag } from "../support/interaction";
import { button, target } from "./fixtures";

const panel = target("dialog", "Stops");
function opened() {
  const ui = mountRetainedPreview("mobile-sheet--nested-scroll");
  ui.resize(400, 800);
  ui.click(button("Choose a stop"));
  ui.settle();
  return ui;
}

test("a sheet takes vertical touch motion on a child button from the original press", () => {
  const ui = mountRetainedPreview("mobile-sheet");
  ui.resize(400, 800);
  ui.click(button("Open filters"));
  ui.settle();
  const filters = target("dialog", "Filters");
  const [x, y] = centerOf(ui.control(button("Apply filters")));
  ui.touchAt("down", x, y);
  ui.touchAt("move", x, y - 7);
  expect(ui.control(filters).bounds.top).toBeCloseTo(400);
  ui.touchAt("move", x, y - 30);
  expect(ui.control(filters).bounds.top).toBeCloseTo(370);
  ui.touchAt("move", x, y - 240);
  expect(ui.control(filters).bounds.top).toBeCloseTo(160);
  ui.touchAt("up", x, y - 240);
  ui.settle();
  expect(ui.control(filters).bounds.top).toBeCloseTo(64);
  const pt = centerOf(ui.control(button("Apply filters")));
  ui.touchAt("down", ...pt);
  ui.touchAt("up", ...pt);
  ui.settle();
  expect(ui.visible(filters)).toBe(false);
});

test("an overflowing vertical list keeps the touch through its edge and never clicks a dragged row", () => {
  const ui = opened();
  const stop = button("Stop 2");
  const [x, y] = centerOf(ui.control(stop));
  const top = ui.control(stop).bounds.top;
  ui.touchAt("down", x, y);
  ui.touchAt("move", x, y - 10);
  ui.touchAt("move", x, y - 42);
  expect(ui.control(stop).bounds.top).toBeCloseTo(top - 32);
  expect(ui.control(panel).bounds.top).toBeCloseTo(400);
  ui.touchAt("move", x, y + 45);
  expect(ui.control(panel).bounds.top).toBeCloseTo(400);
  ui.touchAt("up", x, y + 45);
  ui.settle();
  expect(ui.hasText("Selected stop 2")).toBe(false);
  const pt = centerOf(ui.control(stop));
  ui.touchAt("down", ...pt);
  ui.touchAt("up", ...pt);
  expect(ui.hasText("Selected stop 2")).toBe(true);
});

test("a horizontal shelf scrolls sideways and yields a vertical swipe to the sheet", () => {
  const ui = opened();
  const coastal = button("Coastal");
  const [x, y] = centerOf(ui.control(coastal));
  const before = ui.control(coastal).bounds.left;
  drag(ui, [x, y], [x - 50, y], {input:"touch", frames: 5, holdNs: 150_000_000});
  expect(ui.control(coastal).bounds.left).toBeLessThan(before - 25);
  expect(ui.control(panel).bounds.top).toBeCloseTo(400);
  const [ax, ay] = centerOf(ui.control(button("Airport")));
  drag(ui, [ax, ay], [ax, ay - 230], {
    input: "touch", frames: 3,
    beforeRelease: () => expect(ui.control(panel).bounds.top).toBeCloseTo(170),
  });
  ui.settle();
  expect(ui.control(panel).bounds.top).toBeCloseTo(64);
  expect(ui.hasText("Coastal route")).toBe(true);
});

test("dragging a horizontal slider vertically moves the sheet without editing its value", () => {
  const ui = opened();
  const slider = target("slider", "Map scale");
  const [x, y] = centerOf(ui.control(slider));
  const value = ui.control(slider).numericValue;
  drag(ui, [x, y], [x + 2, y - 230], {input:"touch", frames: 4});
  ui.settle();
  expect(ui.control(panel).bounds.top).toBeCloseTo(64);
  expect(ui.control(slider).numericValue).toBe(value);
});

test("cancelled handoff restores the sheet detent and leaves its child untouched", () => {
  const ui = opened();
  const [x, y] = centerOf(ui.control(button("Airport")));
  drag(ui, [x, y], [x, y - 220], {input: "touch", cancel: true, frames: 4});
  ui.settle();
  expect(ui.control(panel).bounds.top).toBeCloseTo(400);
  expect(ui.hasText("Coastal route")).toBe(true);
});
