import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button } from "./fixtures";

test("an inline notification can be dismissed and restored", () => {
  const ui = mountRetainedPreview("notification");
  expect(ui.hasText("Changes saved")).toBe(true);
  ui.click(button("Dismiss notification"));
  expect(ui.hasText("Changes saved")).toBe(false);
  ui.click(button("Show notification"));
  expect(ui.hasText("Changes saved")).toBe(true);
  expect(ui.control(button("Dismiss notification")).label).toBe("Dismiss notification");
});
