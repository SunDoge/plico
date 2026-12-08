import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { heightOf } from "../support/geometry";
import { button, radio, target } from "./fixtures";

test("mobile appearance follows the system, inherits through child declarations and restores the outer look", () => {
  const ui = mountRetainedPreview("mobile-list--appearance");
  const other = mountRetainedPreview("mobile-list--appearance");
  const systemHeight = process.platform === "darwin" ? 44 : 56;
  const height = (label: string) => heightOf(ui.control(button(label)));
  expect(height("Privacy")).toBe(systemHeight);
  for (const [look, expected] of [["Cupertino", 44], ["Material", 56], ["System", systemHeight]] as const) {
    ui.click(radio(look));
    expect(height("Material example")).toBe(56);
    expect(height("Privacy")).toBe(expected);
    expect(heightOf(ui.control(target("switch", "Allow notifications")))).toBe(expected === 44 ? 31 : 32);
    expect(heightOf(other.control(button("Privacy")))).toBe(systemHeight);
    ui.click(button("Privacy"));
    ui.settle();
    expect(height("Done")).toBe(expected);
    ui.click(button("Done"));
    ui.settle();
  }
});
