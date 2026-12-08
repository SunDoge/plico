import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

test("hover preserves the Sakuga checkbox artwork in both toggle states", () => {
  const ui = mountRetainedPreview("checkbox--sakuga-slash");
  ui.resize(350, 278);
  const checkbox = target("checkbox", "Remember me");
  const { left, top, right, bottom } = ui.control(checkbox).bounds;
  const sample = () => pixels(ui.screenshot(), Math.floor(left), Math.floor(top),
    Math.ceil(right) - Math.floor(left), Math.ceil(bottom) - Math.floor(top));
  const checkHover = () => {
    ui.movePointer(0, 0);
    const resting = sample();
    ui.hover("Remember me");
    expect(sample()).toEqual(resting);
    return resting;
  };
  const unchecked = checkHover();
  ui.click(checkbox);
  const pressed = ui.screenshot().rgba;
  ui.advance(100_000_000);
  const impact = ui.screenshot().rgba;
  expect(impact).not.toEqual(pressed);
  ui.advance(1_100_000_000);
  expect(ui.screenshot().rgba).not.toEqual(impact);
  expect(checkHover()).not.toEqual(unchecked);
}, 15_000);
