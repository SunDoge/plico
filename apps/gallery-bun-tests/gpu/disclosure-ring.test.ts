import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { pixels } from "../support/pixels";
import { button } from "../tests/fixtures";

test("the focused accordion header paints both ring pixels inside the clipped card", () => {
  const ui = mountPreview("accordion");
  ui.resize(500, 400);
  ui.key("Tab");
  for (const label of ["General", "Privacy"]) {
    ui.settle();
    const item = ui.control(button(label));
    expect(item.focused).toBe(true);
    const frame = ui.screenshot();
    const x = Math.floor((item.bounds.left + item.bounds.right) / 2);
    for (const [edge, inward] of [[item.bounds.top, 1], [item.bounds.bottom - 1, -1]] as const) {
      const sample = (depth: number) => Array.from(pixels(frame, x, Math.round(edge + depth * inward), 1));
      const focus = [135, 169, 244, 255];
      // Semantic bounds round separately from snapped raster edges.
      const stripe = Array.from({ length: 6 }, (_, depth) => depth)
        .filter(depth => sample(depth).every((value, channel) => value === focus[channel]));
      expect(stripe.length).toBe(2);
      expect(stripe[1]! - stripe[0]!).toBe(1);
      expect(Math.abs(stripe[0]! - 2)).toBeLessThanOrEqual(1);
    }
    ui.key("ArrowDown");
  }
});
