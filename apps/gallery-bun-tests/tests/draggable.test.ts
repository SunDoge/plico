import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { drag } from "../support/interaction";
import { radio, target } from "./fixtures";

test.each(["Smooth", "Snappy", "Bouncy"])("%s card snaps, resists overscroll and returns on cancellation", preset => {
  const ui = mountRetainedPreview("draggable");
  ui.click(radio(preset));
  const card = () => ui.control(target("group", "Fling card"));
  const [x, y] = centerOf(card());
  const from = card().bounds.left;
  drag(ui, [x, y], [x + 54, y], {input: "touch", frames: 3, frameNs: 16_000_000});
  ui.settle();
  expect(card().bounds.left).toBe(from + 200);
  const [right] = centerOf(card());
  drag(ui, [right, y], [right + 70, y], {input: "touch", frames: 3, cancel: true, beforeRelease: () => {
    const overshoot = centerOf(card())[0] - right;
    expect(overshoot).toBeGreaterThan(0);
    expect(overshoot).toBeLessThan(70);
  }});
  ui.settle();
  expect(card().bounds.left).toBe(from + 200);
  drag(ui, [right, y], [right - 150, y], {input: "touch", frames: 3, holdNs: 100_000_000});
  ui.settle();
  expect(card().bounds.left).toBe(from);
});

test("spring presets have distinct trajectories at the same virtual time", () => {
  const distances = ["Smooth", "Snappy", "Bouncy"].map(preset => {
    const ui = mountRetainedPreview("draggable");
    ui.click(radio(preset));
    const card = () => ui.control(target("group", "Fling card"));
    const [x, y] = centerOf(card());
    drag(ui, [x, y], [x + 120, y], {
      input: "touch", frames: 4, frameNs: 16_000_000, holdNs: 150_000_000,
    });
    ui.advance(200_000_000);
    return centerOf(card())[0] - x;
  });
  expect(distances[0]!).toBeGreaterThan(120);
  expect(distances[0]!).toBeLessThan(distances[1]!);
  expect(distances[1]!).toBeLessThan(distances[2]!);
});

test("the card cursor changes only when a mouse drag crosses the threshold", () => {
  const ui = mountRetainedPreview("draggable");
  const [x, y] = centerOf(ui.control(target("group", "Fling card")));
  ui.movePointer(x, y);
  expect(ui.pointerCursor()).toBe("Grab");
  ui.pressAt(x, y);
  ui.movePointer(x + 2, y);
  expect(ui.pointerCursor()).toBe("Grab");
  ui.movePointer(x + 12, y);
  expect(ui.pointerCursor()).toBe("Grabbing");
  ui.releaseAt(x + 12, y);
  ui.settle();
  expect(ui.pointerCursor()).toBe("Grab");
});

test.each(["touch", "pointer"] as const)("free drag selects a whole snap point with %s", input => {
  const ui = mountRetainedPreview("draggable--free");
  const position = () => centerOf(ui.control(target("group", "Free drag handle")));
  const [x, y] = position();
  // The independent nearest coordinates here are (248, 108), which is not a snap point.
  drag(ui, [x, y], [x + 205, y + 98], { input, frames: 3, frameNs: 16_000_000, holdNs: 100_000_000 });
  ui.settle();
  expect(position()).toEqual([x + 124, y + 108]);
  drag(ui, position(), [x + 158, y + 80], { input, frames: 3, frameNs: 16_000_000 });
  ui.settle();
  expect(position()).toEqual([x + 248, y]);
});

test("free release preserves both offsets and touch cancellation restores them", () => {
  const ui = mountRetainedPreview("draggable--free");
  ui.click(target("checkbox", "Snap to points"));
  const position = () => centerOf(ui.control(target("group", "Free drag handle")));
  const [x, y] = position();
  drag(ui, [x, y], [x + 69, y + 41], { input: "touch", frames: 2, frameNs: 16_000_000 });
  ui.settle();
  expect(position()).toEqual([x + 69, y + 41]);
  drag(ui, position(), [x + 140, y + 85], { input: "touch", frames: 3, cancel: true });
  ui.settle();
  expect(position()).toEqual([x + 69, y + 41]);
});

test("pulling past both bounds resists motion and settles inside the free drag surface", () => {
  const ui = mountRetainedPreview("draggable--free");
  ui.click(target("checkbox", "Snap to points"));
  const position = () => centerOf(ui.control(target("group", "Free drag handle")));
  const [x, y] = position();
  drag(ui, [x, y], [x - 60, y - 42], {
    input: "touch", frames: 4, frameNs: 16_000_000, holdNs: 100_000_000,
    beforeRelease: () => {
      const [left, top] = position();
      expect(left).toBeLessThan(x);
      expect(left).toBeGreaterThan(x - 60);
      expect(top).toBeLessThan(y);
      expect(top).toBeGreaterThan(y - 42);
    },
  });
  ui.settle();
  expect(position()).toEqual([x, y]);
});
