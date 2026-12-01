import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { button, target } from "../tests/fixtures";

test("zoom renders intermediate photograph pixels and resets exactly", () => {
  const ui = mountPreview("mobile-zoom");
  const box = ui.control(target("img", "Shore photograph")).bounds;
  const [x, y] = centerOf(box);
  const strip = () => {
    const { rgba, width } = ui.screenshot();
    const start = (Math.floor(y) * width + Math.ceil(box.left) + 1) * 4;
    return rgba.slice(start, start + (Math.floor(box.right - box.left) - 2) * 4);
  };
  ui.movePointer(x, y);
  ui.settle();
  const initial = strip();
  ui.smartZoom();
  ui.advance(50_000_000);
  const moving = strip();
  ui.settle();
  const enlarged = strip();
  expect(moving).not.toEqual(initial);
  expect(moving).not.toEqual(enlarged);
  ui.click(button("Reset view"));
  ui.settle();
  expect(strip()).toEqual(initial);
}, 15_000);
