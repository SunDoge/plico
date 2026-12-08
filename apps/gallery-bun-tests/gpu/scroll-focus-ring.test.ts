import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { button, target } from "../tests/fixtures";

test("Tab and Shift+Tab reveal the entire custom ring at opposite scroll edges", () => {
  const ui = mountRetainedPreview("scroll--focus-ring");
  ui.resize(500, 400);
  const port = ui.control(target("group", "Commands")).bounds;
  for (let i = 0; i < 6; i++) ui.key("Tab");
  const checkEdge = (label: string, bottom: boolean) => {
    ui.settle();
    const item = ui.control(button(label));
    expect(item.focused).toBe(true);
    expect(bottom ? port.bottom - item.bounds.bottom : item.bounds.top - port.top).toBe(5);
    const frame = ui.screenshot();
    const x = Math.floor((item.bounds.left + item.bounds.right) / 2);
    for (const depth of [0, 1]) {
      const y = bottom ? port.bottom - 1 - depth : port.top + depth;
      expect(Array.from(pixels(frame, x, y, 1))).toEqual([29, 78, 216, 255]);
    }
  };
  checkEdge("Archive", true);
  for (let i = 0; i < 4; i++) ui.key("Tab", ["shift"]);
  checkEdge("Open", false);
});
