import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

test("rating previews an empty star without changing its committed value", () => {
  const ui = mountRetainedPreview("rating");
  const rating = target("slider", "Rating");
  const { left, top, right, bottom } = ui.control(rating).bounds;
  const side = bottom - top;
  const gap = (right - left - 5 * side) / 4;
  const y = (top + bottom) / 2;
  const x = (star: number) => left + side / 2 + star * (side + gap);
  const ink = (star: number) =>
    pixels(ui.screenshot(), Math.floor(x(star)), Math.floor(y), 1).subarray(0, 3);
  const filled = ink(0);
  const empty = ink(4);
  expect(filled).not.toEqual(empty);
  ui.movePointer(x(4), y);
  expect(ink(4)).not.toEqual(empty);
  expect(ui.control(rating).numericValue).toBe(3);
  ui.clickAt(x(4), y);
  expect(ui.control(rating).numericValue).toBe(5);
  ui.clickAt(x(4), y);
  expect(ui.control(rating).numericValue).toBe(0);
  ui.movePointer(0, 0);
  expect(ink(0)).toEqual(empty);
});
