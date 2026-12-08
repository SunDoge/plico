import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

test("color picker paints the hue, brightness and transparency ramps", () => {
  const ui = mountRetainedPreview("color-picker");
  const square = ui.control(target("slider", "Saturation and brightness")).bounds;
  const alpha = ui.control(target("slider", "Opacity")).bounds;
  const frame = ui.screenshot();
  const sample = (x: number, y: number) => Array.from(pixels(frame, Math.round(x), Math.round(y), 1));
  const light = sample(square.left + 10, square.top + 6);
  const hue = sample(square.right - 10, square.top + 6);
  const black = sample(square.right - 10, square.bottom - 6);
  expect(Math.min(...light.slice(0, 3))).toBeGreaterThan(205);
  expect(hue[2]! - hue[1]!).toBeGreaterThan(140);
  expect(Math.max(...black.slice(0, 3))).toBeLessThan(30);
  const checkerA = sample(alpha.left + 10, alpha.top + 4);
  const checkerB = sample(alpha.left + 16, alpha.top + 4);
  expect(Math.abs(checkerA[0]! - checkerB[0]!)).toBeGreaterThan(20);
});
