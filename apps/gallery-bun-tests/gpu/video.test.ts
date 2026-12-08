import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { button, target } from "../tests/fixtures";

test("the GPU presents distinct decoded wave frames, holds on pause and restores the sought frame", () => {
  const ui = mountRetainedPreview("video");
  const bounds = ui.control(target("img", "Moving waves")).bounds;
  const x = Math.floor(bounds.left) + 16;
  const y = Math.floor((bounds.top + bounds.bottom) / 2);
  const sample = () => pixels(ui.screenshot(), x, y, 230);
  const first = sample();
  expect(new Set(first.filter((_, i) => i % 4 === 0)).size).toBeGreaterThan(5);
  ui.advance(100_000_000);
  const moving = sample();
  expect(moving).not.toEqual(first);
  ui.click(button("Pause"));
  ui.advance(500_000_000);
  expect(sample()).toEqual(moving);
  ui.setNumericValue("Playback position", 0);
  expect(sample()).toEqual(first);
}, 15_000);
