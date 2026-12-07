import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

test("the closing popover still paints after its controls leave the accessible tree", () => {
  const ui = mountRetainedPreview("popover");
  ui.focus(target("button", "Quick settings"));
  ui.key("Enter");
  ui.settle();
  const panel = target("dialog", "Quick settings");
  const { left, top, right, bottom } = ui.control(panel).bounds;
  const x = Math.ceil(left + 6);
  const y = Math.floor((top + bottom) / 2);
  const sample = () => pixels(ui.screenshot(), x, y, Math.floor(right) - x - 6);
  const open = sample();
  ui.key("Escape");
  ui.advance(16_000_000);
  expect(ui.visible(panel)).toBe(false);
  const exiting = sample();
  ui.settle();
  const closed = sample();
  expect(open).not.toEqual(closed);
  expect(exiting).not.toEqual(closed);
});
