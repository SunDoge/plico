import { expect } from "bun:test";
import { button, target, testPreview } from "./fixtures";

testPreview("chart-time", "calendar rounding extends both ends and keeps reversed time axes in order", (ui) => {
  const check = (domain: string, rounded: boolean) => {
    expect(ui.hasText(domain)).toBe(true);
    for (const label of ["14:00", "16:00"]) expect(ui.hasText(label)).toBe(rounded);
    expect(ui.hasText("15:00")).toBe(true);
  };
  check("14:00 – 16:00 UTC", true);
  expect(ui.control(target("label", "14:00")).bounds.left).toBeLessThan(ui.control(target("label", "16:00")).bounds.left);
  ui.click(button("Use exact range"));
  check("14:07 – 15:53 UTC", false);
  ui.click(button("Reverse axis"));
  check("15:53 – 14:07 UTC", false);
  ui.click(button("Round range"));
  check("16:00 – 14:00 UTC", true);
  expect(ui.control(target("label", "16:00")).bounds.left).toBeLessThan(ui.control(target("label", "14:00")).bounds.left);
});
