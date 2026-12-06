import { expect, test } from "bun:test";
import { mountPreview, mountRetainedPreview } from "../generated";
import { button } from "./fixtures";

test("the desktop menu driver selects a nested command and preserves the menu on invalid paths", () => {
  const ui = mountRetainedPreview("native-menu");
  const trigger = button("Desktop menu");
  expect(ui.menu()).toBeNull();
  ui.click(trigger);
  const entries = ["Duplicate", "-", "Export"];
  expect(ui.menu()).toEqual(entries);
  for (const invalid of [[], ["Export"], ["Missing"], ["Duplicate", "PDF"], ["Export", "SVG"]]) {
    expect(() => ui.chooseMenuItem(invalid)).toThrow();
    expect(ui.menu()).toEqual(entries);
  }
  ui.chooseMenuItem(["Export", "PDF"]);
  expect(ui.hasText("Exported as PDF")).toBe(true);
  expect(ui.menu()).toBeNull();
  expect(() => ui.chooseMenuItem(["Duplicate"])).toThrow();
  ui.click(trigger);
  ui.closeMenu();
  ui.closeMenu();
  expect(ui.menu()).toBeNull();
  expect(ui.hasText("Exported as PDF")).toBe(true);
});

test("the drawn context menu can be inspected and operated through the same driver", () => {
  const ui = mountPreview("context-menu");
  const anchor = button("Context menu target");
  ui.secondaryClick(anchor);
  expect(ui.menu()).toEqual(["Duplicate", "Unavailable"]);
  expect(() => ui.chooseMenuItem(["Unavailable"])).toThrow();
  ui.closeMenu();
  expect(ui.menu()).toBeNull();
  expect(ui.hasText("Duplicated")).toBe(false);
  ui.focus(anchor);
  ui.key("F10", ["shift"]);
  ui.chooseMenuItem(["Duplicate"]);
  expect(ui.hasText("Duplicated")).toBe(true);
  expect(ui.menu()).toBeNull();
});
