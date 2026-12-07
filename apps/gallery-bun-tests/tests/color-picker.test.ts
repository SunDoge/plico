import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

const well = target("colorwell", "Accent color");
const hex = target("textbox", "Hex");
const square = target("slider", "Saturation and brightness");

test("hex edits preserve alpha, keep authored text while focused, and normalize on blur", () => {
  const ui = mountRetainedPreview("color-well");
  ui.click(well);
  expect(ui.control(square).focused).toBe(true);
  ui.focus(hex);
  ui.key("a", ["primary"]);
  ui.typeText("#0F08");
  expect(ui.control(hex).value).toBe("#0F08");
  expect(ui.control(well).value).toBe("#00ff0088");
  ui.key("a", ["primary"]);
  ui.typeText("invalid");
  expect(ui.control(well).value).toBe("#00ff0088");
  ui.key("Tab");
  expect(ui.control(hex).value).toBe("#00ff0088");
  ui.click(button("Orange"));
  expect(ui.control(well).value).toBe("#f97316");
  ui.key("Escape");
  expect(ui.control(well)).toMatchObject({ expanded: false, focused: true, value: "#f97316" });
});

test("hue is retained for gray and controls use independent saturation, brightness and opacity", () => {
  const ui = mountRetainedPreview("color-well");
  ui.click(well);
  ui.focus(hex);
  ui.key("a", ["primary"]);
  ui.typeText("#808080");
  ui.setNumericValue("Hue", 240);
  expect(ui.control(well).value).toBe("#808080");
  ui.setNumericValue("Saturation and brightness", 100);
  expect(ui.control(well).value).toBe("#000080");
  ui.setNumericValue("Opacity", 0.5);
  expect(ui.control(well).value).toBe("#00008080");

  const box = ui.control(square).bounds;
  ui.pressAt(box.left + 4, box.top + 4);
  ui.movePointer(box.right + 6, box.bottom + 6);
  ui.releaseAt(box.right + 6, box.bottom + 6);
  expect(ui.control(square)).toMatchObject({
    focused: true,
    numericValue: 100,
    value: "100% saturation, 0% brightness",
  });
  expect(ui.control(well).value).toBe("#00000080");
  ui.key("ArrowUp");
  expect(ui.control(square).value).toBe("100% saturation, 1% brightness");
});
