import { expect, test } from "bun:test";
import { drag } from "../support/interaction";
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
      const direction = end ? 1 : -1;
      drag(ui, [x, 220], [x + direction * 75, 220], {
        beforeRelease: () => expect(ui.control(panel).bounds.left).toBeCloseTo(box.left + direction * 75),
      });
      ui.settle();
      expect(ui.control(panel).bounds.left).toBeCloseTo(box.left);
      drag(ui, [x, 220], [x + direction * 190, 220]);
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
