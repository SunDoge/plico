import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { button, radio, target } from "./fixtures";

test.each([
  ["日本語", "次の月", "2026年12月", "日"],
  ["繁體中文", "下個月", "2026年12月", "週日"],
])("calendar follows %s message and date data", (language, next, december, sunday) => {
  const ui = mountPreview("calendar");
  ui.click(radio(language));
  expect(ui.hasText(sunday)).toBe(true);
  ui.click(button(next));
  expect(ui.visible(target("table", december))).toBe(true);
  ui.click(radio("English"));
  expect(ui.visible(target("table", "December 2026"))).toBe(true);
});

test("changing regional settings reorders the week and keeps the selected month", () => {
  const ui = mountPreview("calendar");
  const settings = target("checkbox", "Use British regional settings");
  const sunday = button("November 1, 2026");
  const monday = button("November 2, 2026");
  expect(ui.control(sunday).bounds.left).toBeLessThan(ui.control(monday).bounds.left);
  ui.click(settings);
  expect(ui.control(button("1 November 2026")).bounds.left)
    .toBeGreaterThan(ui.control(button("2 November 2026")).bounds.left);
  ui.click(settings);
  expect(ui.control(sunday).bounds.left).toBeLessThan(ui.control(monday).bounds.left);
});
