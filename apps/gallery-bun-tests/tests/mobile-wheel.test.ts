import { expect, test } from "bun:test";
import { drag } from "../support/interaction";
import { mountRetainedPreview } from "../generated";
import { centerOf, heightOf } from "../support/geometry";
import { radio, target } from "./fixtures";

test("size wheel moves 80 pixels and commits once at rest", () => {
  const ui = mountRetainedPreview("mobile-wheel");
  const size = target("slider", "Size");
  const box = ui.control(size).bounds;
  expect(heightOf(box)).toBe(180);
  expect(ui.hasText("Size: XS (0)")).toBe(true);
  expect(ui.hasText("6XL")).toBe(false);
  const [x, y] = centerOf(box);
  drag(ui, [x, y], [x, y - 80], {
    frames: 8, frameNs: 16_000_000, holdNs: 200_000_000,
    beforeRelease: () => expect(ui.hasText("Size: XS (0)")).toBe(true),
  });
  ui.settle();
  expect(ui.hasText("Size: M (1)")).toBe(true);
  ui.setNumericValue("Size", 9);
  expect(ui.hasText("Size: 6XL (2)")).toBe(true);
  expect(ui.hasText("XS")).toBe(false);
});

test("regional hour wheels preserve the time when changing cycle", () => {
  const ui = mountRetainedPreview("mobile-wheel-time");
  const period = target("slider", "Day period");
  expect(ui.visible(period)).toBe(true);
  ui.setNumericValue("Day period", 1);
  expect(ui.hasText("23:45")).toBe(true);
  ui.setNumericValue("Hour", 11);
  expect(ui.hasText("12:45")).toBe(true);
  ui.setNumericValue("Day period", 0);
  expect(ui.hasText("00:45")).toBe(true);
  ui.click(radio("Chinese (China)"));
  expect(ui.visible(period)).toBe(false);
  expect(ui.hasText("00:45")).toBe(true);
  ui.setNumericValue("Hour", 22);
  ui.setNumericValue("Minute", 8);
  expect(ui.hasText("22:08")).toBe(true);
});

test("date wheels clamp leap days and share selection with the Material calendar", () => {
  const ui = mountRetainedPreview("mobile-wheel-date");
  expect(ui.hasText("January")).toBe(true);
  ui.setNumericValue("Month", 1);
  expect(ui.hasText("2024-02-29")).toBe(true);
  ui.setNumericValue("Year", 101);
  expect(ui.hasText("2025-02-28")).toBe(true);
  ui.click(radio("Material"));
  expect(ui.visible(target("slider", "Month"))).toBe(false);
  expect(ui.visible(target("table", "February 2025"))).toBe(true);
  ui.click(target("button", "2025-02-14"));
  expect(ui.hasText("2025-02-14")).toBe(true);
  ui.click(radio("Cupertino"));
  expect(ui.control(target("slider", "Day")).numericValue).toBe(13);
});
