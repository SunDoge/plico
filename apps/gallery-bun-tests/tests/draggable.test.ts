import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { drag } from "../support/interaction";
import { radio, target } from "./fixtures";

test.each(["Smooth", "Snappy", "Bouncy"])("%s card snaps, resists overscroll and returns on cancellation", preset => {
  const ui = mountPreview("draggable");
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
    const ui = mountPreview("draggable");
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
  const ui = mountPreview("draggable");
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
