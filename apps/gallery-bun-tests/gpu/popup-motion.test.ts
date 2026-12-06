import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { button, target } from "../tests/fixtures";

test("popup pixels fade under the same retained panel when reopening", () => {
  const ui = mountRetainedPreview("popover");
  const trigger = button("Quick settings");
  const dialog = target("dialog", "Quick settings");
  const closed = ui.screenshot();
  ui.click(trigger);
  const { right, top } = ui.control(dialog).bounds;
  const pixel = (frame: ReturnType<typeof ui.screenshot>) =>
    Array.from(pixels(frame, Math.floor(right - 16), Math.floor(top + 12), 1));
  const background = pixel(closed);
  ui.advance(60_000_000);
  const entering = pixel(ui.screenshot());
  expect(entering).not.toEqual(background);
  ui.key("Escape");
  expect(ui.visible(dialog)).toBe(false);
  expect(pixel(ui.screenshot())).toEqual(entering);
  ui.advance(45_000_000);
  const leaving = pixel(ui.screenshot());
  expect(leaving).not.toEqual(entering);
  ui.click(trigger);
  expect(ui.visible(dialog)).toBe(true);
  expect(pixel(ui.screenshot())).toEqual(leaving);
  ui.advance(140_000_000);
  expect(pixel(ui.screenshot())).not.toEqual(leaving);
});
