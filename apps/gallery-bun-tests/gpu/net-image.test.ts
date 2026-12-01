import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { button, target } from "../tests/fixtures";

test("network image fades from transparent over 180 ms and skips fresh cache hits", () => {
  const ui = mountPreview("net-image");
  const bounds = ui.control(target("img", "Coast photograph")).bounds;
  const strip = () => {
    const { rgba, width } = ui.screenshot();
    const x = Math.ceil(bounds.left) + 8;
    const y = Math.floor((bounds.top + bounds.bottom) / 2);
    const start = (y * width + x) * 4;
    return rgba.slice(start, start + 160 * 4);
  };
  const placeholder = strip();
  ui.click(button("Load photo"));
  const start = strip();
  expect(start).not.toEqual(placeholder);
  ui.advance(90_000_000);
  const midway = strip();
  ui.advance(90_000_000);
  const loaded = strip();
  expect(midway).not.toEqual(start);
  expect(midway).not.toEqual(loaded);
  expect(loaded).not.toEqual(placeholder);
  ui.click(button("Clear"));
  expect(strip()).toEqual(placeholder);
  ui.click(button("Use cached photo"));
  expect(strip()).toEqual(loaded);
  ui.click(button("Clear"));
  ui.click(target("checkbox", "Skip fade"));
  ui.click(button("Load photo"));
  expect(strip()).toEqual(loaded);
}, 15_000);
