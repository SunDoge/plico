import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { centerOf, widthOf } from "../support/geometry";
import { button, target } from "./fixtures";

test.each([
  { action: "Pin", distance: 96, offset: 80 },
  { action: "Archive", distance: -170, offset: -160 },
  { action: "Delete", distance: -170, offset: -160 },
])("mobile swipe reveals $action, then activates and closes the row", ({ action, distance, offset }) => {
  const ui = mountPreview("mobile-swipe");
  ui.resize(500, 260);
  const face = () => ui.control(target("label", "Project notes")).bounds;
  const initial = face();
  const [x, y] = centerOf(initial);
  ui.pressAt(x, y);
  ui.movePointer(x + distance, y);
  ui.releaseAt(x + distance, y);
  ui.settle();
  expect(face().left - initial.left).toBeCloseTo(offset);
  expect(ui.hasText("Action: None")).toBe(true);
  expect(widthOf(ui.control(button(action)))).toBeCloseTo(80);
  ui.click(button(action));
  ui.settle();
  expect(ui.hasText("Action: " + action)).toBe(true);
  expect(face().left).toBeCloseTo(initial.left);
});

test("mobile swipe rests after a short drag and honors programmatic close", () => {
  const ui = mountPreview("mobile-swipe");
  const box = ui.control(target("label", "Project notes")).bounds;
  const [x, y] = centerOf(box);
  for (const [dx, expected] of [[24, 0], [72, 80]]) {
    ui.pressAt(x, y);
    ui.movePointer(x + dx, y);
    ui.advance(200_000_000);
    expect(ui.control(target("label", "Project notes")).bounds.left - box.left).toBeCloseTo(dx);
    ui.releaseAt(x + dx, y);
    ui.settle();
    expect(ui.control(target("label", "Project notes")).bounds.left - box.left).toBeCloseTo(expected);
  }
  ui.click(button("Close actions"));
  ui.settle();
  expect(ui.control(target("label", "Project notes")).bounds.left).toBeCloseTo(box.left);
  expect(ui.hasText("Action: None")).toBe(true);
});

test.each([{ pause: false }, { pause: true }])("mobile swipe projects a fresh flick and discards stale velocity (pause $pause)", ({ pause }) => {
  const ui = mountPreview("mobile-swipe");
  const initial = ui.control(target("label", "Project notes")).bounds;
  const [x, y] = centerOf(initial);
  ui.pressAt(x, y);
  ui.advance(16_000_000);
  ui.movePointer(x + 19, y);
  if (pause) ui.advance(60_000_000);
  ui.releaseAt(x + 19, y);
  ui.settle();
  expect(ui.control(target("label", "Project notes")).bounds.left - initial.left).toBeCloseTo(pause ? 0 : 80);
});

test("mobile swipe canceled contact restores the origin without triggering an action", () => {
  const ui = mountPreview("mobile-swipe");
  const face = () => ui.control(target("label", "Project notes")).bounds;
  const initial = face();
  const [x, y] = centerOf(initial);
  ui.touchAt("down", x, y);
  ui.touchAt("move", x - 120, y);
  expect(face().left - initial.left).toBeCloseTo(-120);
  ui.touchAt("cancel", x - 120, y);
  ui.settle();
  expect(face().left).toBeCloseTo(initial.left);
  ui.touchAt("down", x, y);
  ui.touchAt("move", x + 60, y);
  ui.touchAt("up", x + 60, y);
  ui.settle();
  expect(face().left - initial.left).toBeCloseTo(80);
  expect(ui.hasText("Action: None")).toBe(true);
});
