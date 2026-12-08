import { expect, test } from "bun:test";
import { drag } from "../support/interaction";
import { mountRetainedPreview } from "../generated";
import { combinations } from "../support/cases";
import { widthOf } from "../support/geometry";
import { button, target } from "./fixtures";

test.each(combinations({ end: [false, true], dismiss: ["Escape", "outside", "Done", "swipe"] }))(
  "mobile drawer placement and dismissal (right $end, $dismiss)",
  ({ end, dismiss }) => {
    const ui = mountRetainedPreview("mobile-drawer");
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

test.each([{ end: false }, { end: true }])("drawer projects flicks, restores cancelled drags, and clamps its outer edge (right $end)", ({ end }) => {
  const ui = mountRetainedPreview("mobile-drawer");
  ui.resize(640, 480);
  if (end) ui.click(target("switch", "Right edge"));
  const panel = target("dialog", "Navigation");
  ui.click(button("Open drawer"));
  ui.settle();
  const edge = ui.control(panel).bounds.left;
  const direction = end ? 1 : -1;
  const x = edge + (end ? 60 : 240);
  drag(ui, [x, 200], [x - direction * 50, 200], {
    input: "touch", frames: 4,
    beforeRelease: () => expect(ui.control(panel).bounds.left).toBeCloseTo(edge),
  });
  ui.settle();
  drag(ui, [x, 200], [x + direction * 195, 200], {
    input: "touch", cancel: true, frames: 3,
    beforeRelease: () => expect(ui.control(panel).bounds.left).toBeCloseTo(edge + direction * 195),
  });
  ui.settle();
  expect(ui.control(panel).bounds.left).toBeCloseTo(edge);

  // The same distance slowly stays open. Taking the finger off while moving
  // commits the close, even when the touch started on the Done button.
  drag(ui, [x, 200], [x + direction * 65, 200], {
    input: "touch", frames: 3, frameNs: 16_000_000, holdNs: 150_000_000,
  });
  ui.settle();
  expect(ui.control(panel).bounds.left).toBeCloseTo(edge);
  const done = ui.control(button("Done")).bounds;
  const bx = (done.left + done.right) / 2;
  const by = (done.top + done.bottom) / 2;
  drag(ui, [bx, by], [bx + direction * 65, by], {
    input: "touch", frames: 3, frameNs: 16_000_000,
    beforeRelease: () => expect(ui.control(panel).bounds.left).toBeCloseTo(edge + direction * 65),
  });
  ui.settle();
  expect(ui.visible(panel)).toBe(false);
});

test("catching an opening drawer holds its displayed position until release", () => {
  const ui = mountRetainedPreview("mobile-drawer");
  ui.resize(640, 480);
  ui.click(button("Open drawer"));
  const panel = target("dialog", "Navigation");
  for (let i = 0; i < 30 && ui.control(panel).bounds.left < -130; i++) {
    ui.advance(16_000_000);
  }
  const box = ui.control(panel).bounds;
  expect(box.left).toBeGreaterThan(-150);
  expect(box.left).toBeLessThan(-10);
  const x = box.right - 30;
  ui.touchAt("down", x, 200);
  ui.advance(100_000_000);
  expect(ui.control(panel).bounds.left).toBeCloseTo(box.left);
  ui.touchAt("move", x - 20, 200);
  expect(ui.control(panel).bounds.left).toBeCloseTo(box.left - 20);
  ui.touchAt("cancel", x - 20, 200);
  ui.settle();
  expect(ui.control(panel).bounds.left).toBeCloseTo(0);
});
