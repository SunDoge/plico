import { expect, test } from "bun:test";
import { drag } from "../support/interaction";
import { mountRetainedPreview } from "../generated";
import { button, clickAndSettle, target } from "./fixtures";
import { centerOf, widthOf } from "../support/geometry";

test.each([320, 600])("mobile pages swipe one at a time and survive a resize at width %d", width => {
  const ui = mountRetainedPreview("mobile-pager");
  ui.resize(width, 420);
  const group = target("group", "Pages");
  const box = ui.control(group).bounds;
  const [x, y] = centerOf(box);
  expect(ui.hasText("Page 1 of 5")).toBe(true);
  expect(ui.hasText("Trash")).toBe(false);
  const from = x + widthOf(box) * 0.35;
  const to = x - widthOf(box) * 0.35;
  drag(ui, [from, y], [to, y], { input: "touch" });
  ui.settle();
  expect(ui.hasText("Page 2 of 5")).toBe(true);
  clickAndSettle(ui, button("Next"));
  expect(ui.hasText("Page 3 of 5")).toBe(true);
  ui.resize(width + 100, 480);
  ui.settle();
  expect(ui.hasText("Page 3 of 5")).toBe(true);
  expect(ui.control(target("heading", "Notes")).bounds.left).toBeGreaterThanOrEqual(ui.control(group).bounds.left);
});

test("pager rubber-bands at its first edge, cancels back, and advances one page on a short throw", () => {
  const ui = mountRetainedPreview("mobile-pager");
  ui.resize(400, 420);
  ui.settle();
  const [x, y] = centerOf(ui.control(target("group", "Pages")));
  const inbox = target("heading", "Inbox");
  const left = ui.control(inbox).bounds.left;
  drag(ui, [x, y], [x + 110, y], { input: "touch", frames: 3, beforeRelease: () => {
    const travel = ui.control(inbox).bounds.left - left;
    expect(travel).toBeGreaterThan(0);
    expect(travel).toBeLessThan(110);
  } });
  ui.settle();
  expect(ui.hasText("Page 1 of 5")).toBe(true);
  drag(ui, [x, y], [x - 90, y], { input: "touch", cancel: true, frames: 3 });
  ui.settle();
  expect(ui.hasText("Page 1 of 5")).toBe(true);
  drag(ui, [x, y], [x - 65, y], { input: "touch", frames: 3, frameNs: 16_000_000 });
  ui.settle();
  expect(ui.hasText("Page 2 of 5")).toBe(true);
});
