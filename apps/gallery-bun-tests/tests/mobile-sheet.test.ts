import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { combinations } from "../support/cases";
import { centerOf, heightOf } from "../support/geometry";
import { button, radio, target } from "./fixtures";

test.each(combinations({ locked: [false, true], dismiss: ["Escape", "outside", "drag"] }))(
  "mobile sheet detents, rotation and dismissal (locked $locked, $dismiss)", ({ locked, dismiss }) => {
    const ui = mountPreview("mobile-sheet");
    ui.resize(400, 800);
    if (locked) ui.click(target("switch", "Require confirmation"));
    ui.click(button("Open filters"));
    ui.settle();
    const panel = target("dialog", "Filters");
    expect(ui.control(panel).bounds.top).toBeCloseTo(400);
    ui.pressAt(200, 410);
    ui.movePointer(200, 80);
    expect(ui.control(panel).bounds.top).toBeCloseTo(70);
    ui.releaseAt(200, 80);
    ui.settle();
    expect(ui.control(panel).bounds.top).toBeCloseTo(64);
    ui.resize(800, 400);
    ui.settle();
    expect(ui.control(panel).bounds.top).toBeCloseTo(32);
    if (dismiss === "Escape") ui.key("Escape");
    else if (dismiss === "outside") ui.clickAt(10, 10);
    else {
      ui.pressAt(400, 40);
      ui.movePointer(400, 398);
      ui.releaseAt(400, 398);
    }
    ui.settle();
    expect(ui.visible(panel)).toBe(locked);
    if (locked) {
      ui.click(button("Apply filters"));
      ui.settle();
      expect(ui.visible(panel)).toBe(false);
    }
    ui.click(button("Open filters"));
    ui.settle();
    expect(ui.control(panel).bounds.top).toBeCloseTo(200);
  },
);

test.each(["Cupertino", "Material"])("mobile action sheet choices (%s)", look => {
  const ui = mountPreview("mobile-sheet-actions");
  ui.resize(440, 640);
  ui.click(radio(look));
  const open = () => { ui.click(button("Manage photo")); ui.settle(); };
  open();
  const apple = look === "Cupertino";
  const panel = target("dialog", "Photo");
  expect(ui.hasText("Choose an action")).toBe(apple);
  expect(ui.visible(button("Cancel"))).toBe(apple);
  expect(heightOf(ui.control(button("Share")))).toBeCloseTo(apple ? 57 : 52);
  const disabled = ui.control(button("Move"));
  expect(disabled.disabled).toBe(true);
  ui.clickAt(...centerOf(disabled));
  ui.settle();
  expect(ui.visible(panel)).toBe(true);
  expect(ui.hasText("Selected: Move")).toBe(false);
  if (apple) ui.click(button("Cancel")); else ui.key("Escape");
  ui.settle();
  expect(ui.visible(panel)).toBe(false);
  open();
  ui.click(button("Delete"));
  ui.settle();
  expect(ui.visible(panel)).toBe(false);
  expect(ui.hasText("Selected: Delete")).toBe(true);
});
