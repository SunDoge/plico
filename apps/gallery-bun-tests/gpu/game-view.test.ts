import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";

test("ship pixels interpolate between fixed simulation ticks", () => {
  const ui = mountRetainedPreview("game-view");
  const box = ui.control({ role: "group", label: "Flight deck" }).bounds;
  const row = () => pixels(ui.screenshot(), Math.ceil(box.left),
    Math.floor(box.bottom) - 13, Math.floor(box.right - box.left));
  const start = row();
  ui.keyDown("d");
  ui.advance(16_666_666);
  expect(ui.hasText("Position +3 · Shots 0")).toBe(true);
  expect(row()).toEqual(start);
  ui.advance(8_333_333);
  expect(ui.hasText("Position +3 · Shots 0")).toBe(true);
  const halfway = row();
  expect(halfway).not.toEqual(start);
  ui.advance(8_333_333);
  expect(ui.hasText("Position +6 · Shots 0")).toBe(true);
  expect(row()).not.toEqual(halfway);
}, 15_000);
