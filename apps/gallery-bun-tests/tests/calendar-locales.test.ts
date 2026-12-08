import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, radio, target } from "./fixtures";

test.each([
  ["日本語", "次の月", "2026年12月", "日"],
  ["繁體中文", "下個月", "2026年12月", "週日"],
])("calendar follows %s message and date data", (language, next, december, sunday) => {
  const ui = mountRetainedPreview("calendar");
  ui.click(radio(language));
  expect(ui.hasText(sunday)).toBe(true);
  ui.click(button(next));
  expect(ui.visible(target("table", december))).toBe(true);
  ui.click(radio("English"));
  expect(ui.visible(target("table", "December 2026"))).toBe(true);
});

test("changing regional settings reorders the week and keeps the selected month", () => {
  const ui = mountRetainedPreview("calendar");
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

test("pseudo-locales change the calendar's accessible labels and mirror the day grid", () => {
  const ui = mountRetainedPreview("calendar--pseudo-locales");
  const first = button("November 1, 2026");
  const second = button("November 2, 2026");
  expect(ui.control(first).bounds.left).toBeLessThan(ui.control(second).bounds.left);
  expect(ui.visible(button("[Ñéẋţ ɱöñţĥ one]"))).toBe(true);
  ui.click(radio("Bidirectional"));
  expect(ui.control(first).bounds.left).toBeGreaterThan(ui.control(second).bounds.left);
  const word = (text: string) => "\u200f\u202e" + text + "\u202c\u200f";
  ui.click(button(word("Next") + " " + word("month")));
  expect(ui.visible(target("table", "December 2026"))).toBe(true);
});
