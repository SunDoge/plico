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

test("network SVG fades and crops or contains the same vector", () => {
  const ui = mountPreview("net-image--vector");
  const box = ui.control(target("img", "Plico logo")).bounds;
  const sampleRow = () => {
    const { rgba, width } = ui.screenshot();
    const offset = (Math.floor((box.top + box.bottom) / 2) * width + Math.ceil(box.left)) * 4;
    return rgba.slice(offset, offset + 160 * 4);
  };
  ui.click(button("Load logo"));
  const transparent = sampleRow();
  ui.advance(90_000_000);
  const half = sampleRow();
  ui.advance(90_000_000);
  const contained = sampleRow();
  expect(half).not.toEqual(transparent);
  expect(half).not.toEqual(contained);
  const colored = (row: Uint8Array) => {
    let blues = 0;
    for (let i = 0; i < row.length; i += 4) if (row[i + 2]! - row[i]! > 60) blues++;
    return blues;
  };
  const narrow = colored(contained);
  expect(narrow).toBeGreaterThan(12);
  ui.click(target("checkbox", "Crop to fill"));
  expect(colored(sampleRow())).toBeGreaterThan(narrow * 1.5);
}, 15_000);
