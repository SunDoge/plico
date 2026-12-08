import { expect, test } from "bun:test";
import { drag } from "../support/interaction";
import { mountRetainedPreview } from "../generated";
import { combinations } from "../support/cases";
import { centerOf, heightOf } from "../support/geometry";
import { button, radio, target } from "./fixtures";

test.each(combinations({ locked: [false, true], dismiss: ["Escape", "outside", "drag"] }))(
  "mobile sheet detents, rotation and dismissal (locked $locked, $dismiss)", ({ locked, dismiss }) => {
    const ui = mountRetainedPreview("mobile-sheet");
    ui.resize(400, 800);
    if (locked) ui.click(target("switch", "Require confirmation"));
    ui.click(button("Open filters"));
    ui.settle();
    const panel = target("dialog", "Filters");
    expect(ui.control(panel).bounds.top).toBeCloseTo(400);
    drag(ui, [200, 410], [200, 80], {
      beforeRelease: () => expect(ui.control(panel).bounds.top).toBeCloseTo(70),
    });
    ui.settle();
    expect(ui.control(panel).bounds.top).toBeCloseTo(64);
    ui.resize(800, 400);
    ui.settle();
    expect(ui.control(panel).bounds.top).toBeCloseTo(32);
    if (dismiss === "Escape") ui.key("Escape");
    else if (dismiss === "outside") ui.clickAt(10, 10);
    else drag(ui, [400, 40], [400, 398]);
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
  const ui = mountRetainedPreview("mobile-sheet-actions");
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

test.each(["Cupertino", "Material"])("an open %s action sheet keeps actions above changing system bars", look => {
  const ui = mountRetainedPreview("mobile-sheet-actions");
  ui.resize(400, 800);
  ui.click(radio(look));
  ui.click(button("Manage photo"));
  ui.settle();
  const panel = target("dialog", "Photo");
  const action = button(look === "Cupertino" ? "Cancel" : "Share");
  const before = ui.control(action).bounds.top;
  const top = ui.control(panel).bounds.top;
  ui.setSafeArea(20, 0, 38, 0);
  ui.settle();
  expect(ui.control(panel).bounds.bottom).toBe(800);
  expect(ui.control(panel).bounds.top).toBeCloseTo(top - 38);
  expect(ui.control(action).bounds.top).toBeCloseTo(before - 38);
  ui.click(button("Share"));
  ui.settle();
  expect(ui.visible(panel)).toBe(false);
  expect(ui.hasText("Selected: Share")).toBe(true);
});
