import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { button, target } from "./fixtures";

const photo = target("img", "Shore photograph");

test("pinch preserves its focal point; pan and wheel clamp to the enlarged photograph", () => {
  const ui = mountRetainedPreview("mobile-zoom");
  const [x, y] = centerOf(ui.control(photo));
  ui.movePointer(x + 40, y - 20);
  ui.pinch(1);
  expect(ui.hasText("Scale 2.00 · X -40.0 · Y 20.0")).toBe(true);
  ui.pan(12, -4);
  expect(ui.hasText("Scale 2.00 · X -28.0 · Y 16.0")).toBe(true);
  ui.scroll(x, y, 1000, -1000);
  expect(ui.hasText("Scale 2.00 · X -140.0 · Y 90.0")).toBe(true);
  ui.pinch(8, "cancelled");
  expect(ui.hasText("Scale 2.00 · X -140.0 · Y 90.0")).toBe(true);
  ui.click(button("Reset view"));
  ui.settle();
  expect(ui.hasText("Scale 1.00 · X 0.0 · Y 0.0")).toBe(true);
});

test.each(["native", "mouse"])("double tap zooms at the pointer and resets (%s)", input => {
  const ui = mountRetainedPreview("mobile-zoom");
  const [x, y] = centerOf(ui.control(photo));
  ui.movePointer(x + 24, y + 12);
  const twice = () => {
    if (input === "native") ui.smartZoom();
    else {
      ui.clickAt(x + 24, y + 12);
      ui.advance(80_000_000);
      ui.clickAt(x + 24, y + 12);
    }
  };
  twice();
  expect(ui.hasText("Scale 2.00 · X -24.0 · Y -12.0")).toBe(true);
  ui.advance(800_000_000);
  twice();
  expect(ui.hasText("Scale 1.00 · X 0.0 · Y 0.0")).toBe(true);
});

test("two touch contacts pinch around their moving midpoint", () => {
  const ui = mountRetainedPreview("mobile-zoom");
  const [x, y] = centerOf(ui.control(photo));
  ui.touchAt("down", x - 20, y, 1, true);
  ui.touchAt("down", x + 20, y, 2, false);
  ui.touchAt("move", x + 60, y, 2, false);
  ui.touchAt("up", x + 60, y, 2, false);
  ui.touchAt("up", x - 20, y, 1, true);
  ui.settle();
  expect(ui.hasText("Scale 2.00 · X -20.0 · Y 0.0")).toBe(true);
});

test("raw pinch consumes overlapping native pinch events", () => {
  const ui = mountRetainedPreview("mobile-zoom");
  const [x, y] = centerOf(ui.control(photo));
  ui.touchAt("down", x - 20, y, 3, true);
  ui.touchAt("down", x + 20, y, 4, false);
  ui.touchAt("move", x + 60, y, 4, false);
  ui.pinch(1);
  ui.touchAt("up", x + 60, y, 4, false);
  ui.touchAt("up", x - 20, y, 3, true);
  expect(ui.hasText("Scale 2.00 · X -20.0 · Y 0.0")).toBe(true);
});

test("a second tap from a new primary contact completes a double tap", () => {
  const ui = mountRetainedPreview("mobile-zoom");
  const [x, y] = centerOf(ui.control(photo));
  for (const id of [10, 11]) {
    ui.touchAt("down", x, y, id, true);
    ui.touchAt("up", x, y, id, true);
    ui.advance(80_000_000);
  }
  expect(ui.hasText("Scale 2.00 · X 0.0 · Y 0.0")).toBe(true);
});
