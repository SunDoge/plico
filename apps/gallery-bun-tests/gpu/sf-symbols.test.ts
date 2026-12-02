import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { target } from "../tests/fixtures";

test("system symbol artwork retains its tint and each named square on this host", () => {
  const ui = mountPreview("icons--system");
  const { width, rgba } = ui.screenshot();
  for (const [label, side] of [["folder", 28], ["archivebox", 36], ["message", 32]] as const) {
    const box = ui.control(target("img", label)).bounds;
    expect(box.right - box.left).toBeCloseTo(side, 1);
    expect(box.bottom - box.top).toBeCloseTo(side, 1);
    if (label === "archivebox") {
      let tinted = 0;
      for (let y = Math.ceil(box.top); y < box.bottom; y++) {
        for (let x = Math.ceil(box.left); x < box.right; x++) {
          const i = 4 * (width * y + x);
          if (Math.abs(rgba[i] - 168) < 5 && Math.abs(rgba[i+1] - 81) < 5 && Math.abs(rgba[i+2] - 33) < 5) tinted++;
        }
      }
      expect(tinted).toBeGreaterThan(12);
    }
  }
});
