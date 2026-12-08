import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

test("Sakuga speech artwork enters and exits on the GPU", () => {
  const ui = mountRetainedPreview("tooltip--sakuga-speech");
  ui.resize(350, 278);
  const tip = target("tooltip", "Helpful hint!");
  ui.hover("Help");
  const { left, top, right, bottom } = ui.control(tip).bounds;
  const sample = () => pixels(
    ui.screenshot(),
    Math.floor(left),
    Math.floor(top),
    Math.ceil(right) - Math.floor(left),
    Math.ceil(bottom) - Math.floor(top),
  );
  const initial = sample();
  ui.advance(175_000_000);
  const open = sample();
  expect(open).not.toEqual(initial);
  ui.movePointer(10, 10);
  expect(ui.visible(tip)).toBe(false);
  expect(sample()).toEqual(open);
  ui.advance(1_100_000_000);
  expect(sample()).toEqual(initial);
}, 15_000);
