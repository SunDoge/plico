import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { radio, target } from "../tests/fixtures";

test.each(["Cupertino", "Material"])("mobile switch thumb travels across the painted track (%s)", look => {
  const ui = mountRetainedPreview("mobile-switch");
  ui.click(radio(look));
  ui.settle();
  const toggle = target("switch", "Notifications");
  const box = ui.control(toggle).bounds;
  const apple = look === "Cupertino";
  const sampleThumb = () => {
    const { rgba, width } = ui.screenshot();
    const y = Math.floor((box.top + box.bottom) / 2);
    const pixels: number[] = [];
    for (let x = Math.ceil(box.left) + 1; x < Math.floor(box.right) - 1; x++) {
      const i = (y * width + x) * 4;
      if (rgba[i] >= 250 && rgba[i + 1] >= 250 && rgba[i + 2] >= 250) pixels.push(x);
    }
    expect(pixels.length).toBeGreaterThan(0);
    return { center: (pixels[0] + pixels[pixels.length - 1] + 1) / 2 - box.left, diameter: pixels.length };
  };
  const off = sampleThumb();
  expect(Math.abs(off.diameter - (apple ? 27 : 16))).toBeLessThanOrEqual(2);
  ui.click(toggle);
  ui.advance(60_000_000);
  const moving = sampleThumb();
  ui.settle();
  const on = sampleThumb();
  expect(moving.center).toBeGreaterThan(off.center);
  expect(moving.center).toBeLessThan(on.center);
  expect(Math.abs(on.center - off.center - 20)).toBeLessThanOrEqual(1);
  expect(Math.abs(on.diameter - (apple ? 27 : 24))).toBeLessThanOrEqual(2);
}, 15_000);
