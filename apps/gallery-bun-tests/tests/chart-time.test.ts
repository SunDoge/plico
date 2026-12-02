import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { button } from "./fixtures";

test("calendar rounding extends both ends and keeps reversed time axes in order", () => {
  const ui = mountPreview("chart-time");
  const check = (domain: string, rounded: boolean) => {
    expect(ui.hasText(domain)).toBe(true);
    for (const label of ["14:00", "16:00"]) expect(ui.hasText(label)).toBe(rounded);
    expect(ui.hasText("15:00")).toBe(true);
  };
  check("14:00 – 16:00 UTC", true);
  expect(ui.placedTextBounds("14:00").left).toBeLessThan(ui.placedTextBounds("16:00").left);
  ui.click(button("Use exact range"));
  check("14:07 – 15:53 UTC", false);
  ui.click(button("Reverse axis"));
  check("15:53 – 14:07 UTC", false);
  ui.click(button("Round range"));
  check("16:00 – 14:00 UTC", true);
  expect(ui.placedTextBounds("16:00").left).toBeLessThan(ui.placedTextBounds("14:00").left);
});
