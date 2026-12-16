import { expect, test } from "bun:test";
import { drag } from "../support/interaction";
import { mountRetainedPreview } from "../generated";
import { centerOf, widthOf } from "../support/geometry";
import { button, target } from "./fixtures";

test.each([
  { action: "Pin", distance: 96, offset: 80 },
  { action: "Archive", distance: -170, offset: -160 },
  { action: "Delete", distance: -170, offset: -160 },
])("mobile swipe reveals $action, then activates and closes the row", ({ action, distance, offset }) => {
  const ui = mountRetainedPreview("mobile-swipe");
  ui.resize(500, 260);
  const face = () => ui.control(target("label", "Project notes")).bounds;
  const initial = face();
  const [x, y] = centerOf(initial);
  drag(ui, [x, y], [x + distance, y]);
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
  const ui = mountRetainedPreview("mobile-swipe");
  const box = ui.control(target("label", "Project notes")).bounds;
  const [x, y] = centerOf(box);
  for (const [dx, expected] of [[24, 0], [72, 80]]) {
    drag(ui, [x, y], [x + dx, y], {
      holdNs: 200_000_000,
      beforeRelease: () => expect(ui.control(target("label", "Project notes")).bounds.left - box.left).toBeCloseTo(dx),
    });
    ui.settle();
    expect(ui.control(target("label", "Project notes")).bounds.left - box.left).toBeCloseTo(expected);
  }
  ui.click(button("Close actions"));
  ui.settle();
  expect(ui.control(target("label", "Project notes")).bounds.left).toBeCloseTo(box.left);
  expect(ui.hasText("Action: None")).toBe(true);
});

test.each([{ pause: false }, { pause: true }])("mobile swipe projects a fresh flick and discards stale velocity (pause $pause)", ({ pause }) => {
  const ui = mountRetainedPreview("mobile-swipe");
  const initial = ui.control(target("label", "Project notes")).bounds;
  const [x, y] = centerOf(initial);
  drag(ui, [x, y], [x + 19, y], { frameNs: 16_000_000, holdNs: pause ? 60_000_000 : 0 });
  ui.settle();
  expect(ui.control(target("label", "Project notes")).bounds.left - initial.left).toBeCloseTo(pause ? 0 : 80);
});

test("mobile swipe canceled contact restores the origin without triggering an action", () => {
  const ui = mountRetainedPreview("mobile-swipe");
  const face = () => ui.control(target("label", "Project notes")).bounds;
  const initial = face();
  const [x, y] = centerOf(initial);
  drag(ui, [x, y], [x - 120, y], {
    input: "touch", cancel: true,
    beforeRelease: () => expect(face().left - initial.left).toBeCloseTo(-120),
  });
  ui.settle();
  expect(face().left).toBeCloseTo(initial.left);
  drag(ui, [x, y], [x + 60, y], { input: "touch" });
  ui.settle();
  expect(face().left - initial.left).toBeCloseTo(80);
  expect(ui.hasText("Action: None")).toBe(true);
});

test("closed actions stay out of Tab and accessibility; revealing only part of a side exposes just that action", () => {
  const ui = mountRetainedPreview("mobile-swipe");
  ui.resize(500, 260);
  ui.settle();
  const names = () => ui.controls("button").map(b => b.label);
  expect(names()).toEqual(["Close actions"]);
  ui.key("Tab");
  ui.key("Tab");
  ui.key("Enter");
  expect(ui.hasText("Action: None")).toBe(true);
  expect(() => ui.click(button("Delete"))).toThrow();
  const [x, y] = centerOf(ui.control(target("label", "Project notes")));
  ui.touchAt("down", x, y);
  ui.touchAt("move", x - 32, y);
  expect(names()).toEqual(["Close actions", "Delete"]);
  ui.touchAt("move", x - 95, y);
  expect(names()).toEqual(["Close actions", "Archive", "Delete"]);
  ui.touchAt("cancel", x - 95, y);
  ui.settle();
  expect(names()).toEqual(["Close actions"]);
  expect(ui.hasText("Action: None")).toBe(true);

  drag(ui, [x, y], [x + 75, y], { input: "touch" });
  ui.settle();
  expect(names()).toEqual(["Close actions", "Pin"]);
  ui.focus(button("Close actions"));
  ui.key("Tab");
  expect(ui.control(button("Pin")).focused).toBe(true);
  ui.key("Enter");
  ui.settle();
  expect(ui.hasText("Action: Pin")).toBe(true);
  expect(names()).toEqual(["Close actions"]);
});

test.each([{ rtl: false }, { rtl: true }])("scrollable swipe rows preserve row clicks, scroll vertically, and reveal the logical side (RTL $rtl)", ({ rtl }) => {
  const ui = mountRetainedPreview("mobile-swipe--list");
  ui.resize(480, 380);
  if (rtl) ui.click(target("checkbox", "Right-to-left layout"));
  ui.settle();
  const actions = () => ui.controls("button").map(b => b.label).filter(l => ["Pin", "Archive", "Delete"].includes(l ?? ""));
  expect(actions()).toEqual([]);
  const face = button("Message 2");
  const pt = centerOf(ui.control(face));
  ui.touchAt("down", ...pt);
  ui.touchAt("up", ...pt);
  expect(ui.hasText("Open message 2")).toBe(true);
  const before = ui.control(face).bounds;
  drag(ui, pt, [pt[0], pt[1] - 30], { input: "touch", frames: 3, holdNs: 180_000_000 });
  ui.settle();
  expect(ui.control(face).bounds.top).toBeLessThan(before.top);
  expect(actions()).toEqual([]);
  const [x, y] = centerOf(ui.control(face));
  const direction = rtl ? 1 : -1;
  drag(ui, [x, y], [x + 150 * direction, y], { input: "touch", frames: 3 });
  ui.settle();
  expect(actions()).toEqual(["Archive", "Delete"]);
  const archive = ui.control(button("Archive")).bounds;
  const delta = archive.left - before.left;
  if (rtl) expect(delta).toBeLessThan(85);
  else expect(delta).toBeGreaterThan(200);
  const a = centerOf(archive);
  ui.touchAt("down", ...a);
  ui.touchAt("up", ...a);
  ui.settle();
  expect(ui.hasText("Archive message 2")).toBe(true);
  expect(actions()).toEqual([]);
  const start = centerOf(ui.control(face));
  drag(ui, start, [start[0] - 75 * direction, start[1]], { input: "touch", frames: 3 });
  ui.settle();
  expect(actions()).toEqual(["Pin"]);
  ui.click(button("Pin"));
  ui.settle();
  expect(ui.hasText("Pin message 2")).toBe(true);
  expect(actions()).toEqual([]);
});

test("gesture ownership survives an axis change and cancellation releases the row", () => {
  const ui = mountRetainedPreview("mobile-swipe--list");
  ui.resize(480, 380);
  ui.settle();
  const face = button("Message 2");
  const bounds = () => ui.control(face).bounds;
  const initial = bounds();
  const [x, y] = centerOf(ui.control(face));
  ui.touchAt("down", x, y);
  ui.touchAt("move", x - 2, y - 1);
  expect(bounds()).toEqual(initial);
  ui.touchAt("move", x - 40, y);
  expect(bounds().left).toBeLessThan(initial.left - 30);
  ui.touchAt("move", x - 42, y - 96);
  expect(bounds().top).toBeCloseTo(initial.top);
  ui.touchAt("cancel", x - 42, y - 96);
  ui.settle();
  expect(bounds().left).toBeCloseTo(initial.left);
  expect(ui.hasText("Open message 2")).toBe(false);
  ui.touchAt("down", x, y);
  ui.touchAt("up", x, y);
  expect(ui.hasText("Open message 2")).toBe(true);
});
