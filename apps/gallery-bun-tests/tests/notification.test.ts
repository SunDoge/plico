import { expect } from "bun:test";
import { button, testPreview } from "./fixtures";

testPreview("notification", "an inline notification can be dismissed and restored", (ui) => {
  expect(ui.hasText("Changes saved")).toBe(true);
  ui.click(button("Dismiss notification"));
  expect(ui.hasText("Changes saved")).toBe(false);
  ui.click(button("Show notification"));
  expect(ui.hasText("Changes saved")).toBe(true);
  expect(ui.control(button("Dismiss notification")).label).toBe("Dismiss notification");
});
