import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { button, target } from "./fixtures";
import { centerOf, widthOf } from "../support/geometry";

test.each([320, 600])("mobile pages swipe one at a time and survive a resize at width %d", width => {
  const ui = mountPreview("mobile-pager");
  ui.resize(width, 420);
  const group = target("group", "Pages");
  const box = ui.control(group).bounds;
  const [x, y] = centerOf(box);
  expect(ui.hasText("Page 1 of 5")).toBe(true);
  expect(ui.hasText("Trash")).toBe(false);
  const from = x + widthOf(box) * 0.35;
  const to = x - widthOf(box) * 0.35;
  ui.touchAt("down", from, y);
  ui.touchAt("move", to, y);
  ui.touchAt("up", to, y);
  ui.settle();
  expect(ui.hasText("Page 2 of 5")).toBe(true);
  ui.click(button("Next"));
  ui.settle();
  expect(ui.hasText("Page 3 of 5")).toBe(true);
  ui.resize(width + 100, 480);
  ui.settle();
  expect(ui.hasText("Page 3 of 5")).toBe(true);
  expect(ui.control(target("heading", "Notes")).bounds.left).toBeGreaterThanOrEqual(ui.control(group).bounds.left);
});
