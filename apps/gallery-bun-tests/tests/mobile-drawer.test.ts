import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { combinations } from "../support/cases";
import { widthOf } from "../support/geometry";
import { button, target } from "./fixtures";

test.each(combinations({ end: [false, true], dismiss: ["Escape", "outside", "Done", "swipe"] }))(
  "mobile drawer placement and dismissal (right $end, $dismiss)",
  ({ end, dismiss }) => {
    const ui = mountPreview("mobile-drawer");
    ui.resize(640, 480);
    if (end) ui.click(target("switch", "Right edge"));
    const panel = target("dialog", "Navigation");
    ui.click(button("Open drawer"));
    ui.settle();
    const box = ui.control(panel).bounds;
    expect(widthOf(box)).toBeCloseTo(300);
    expect(box.left).toBeCloseTo(end ? 340 : 0);
    expect(box.top).toBeCloseTo(0);
    expect(box.bottom).toBeCloseTo(480);
    if (dismiss === "swipe") {
      const x = end ? 380 : 260;
      ui.pressAt(x, 220);
      ui.movePointer(x + (end ? 75 : -75), 220);
      expect(ui.control(panel).bounds.left).toBeCloseTo(box.left + (end ? 75 : -75));
      ui.releaseAt(x + (end ? 75 : -75), 220);
      ui.settle();
      expect(ui.control(panel).bounds.left).toBeCloseTo(box.left);
      ui.pressAt(x, 220);
      ui.movePointer(x + (end ? 190 : -190), 220);
      ui.releaseAt(x + (end ? 190 : -190), 220);
    } else if (dismiss === "outside") ui.clickAt(end ? 20 : 620, 220);
    else if (dismiss === "Escape") ui.key("Escape");
    else ui.click(button("Done"));
    ui.settle();
    expect(ui.visible(panel)).toBe(false);
    ui.click(button("Open drawer"));
    ui.settle();
    expect(ui.control(panel).bounds.left).toBeCloseTo(box.left);
  },
);
