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
