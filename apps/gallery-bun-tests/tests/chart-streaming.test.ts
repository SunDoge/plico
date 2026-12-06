import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button } from "./fixtures";

test("streaming chart rolls past two windows, pauses and resumes on its virtual clock", () => {
  const ui = mountRetainedPreview("chart-streaming");
  expect(ui.hasText("1 kHz per channel · 0.000 s")).toBe(true);
  for (let i = 0; i < 8; i++) ui.advance(4_000_000_000);
  expect(ui.hasText("1 kHz per channel · 32.000 s")).toBe(true);
  ui.click(button("Pause"));
  ui.advance(2_000_000_000);
  ui.resize(480, 300);
  expect(ui.hasText("1 kHz per channel · 32.000 s")).toBe(true);
  ui.click(button("Resume"));
  ui.advance(17_000_000);
  expect(ui.hasText("1 kHz per channel · 32.017 s")).toBe(true);
});

test("one virtual frame can cross a full streaming window", () => {
  const ui = mountRetainedPreview("chart-streaming");
  for (const invalid of [-1, 0.5, NaN, Infinity, Number.MAX_SAFE_INTEGER + 1]) {
    expect(() => ui.advance(invalid)).toThrow("safe integer");
    expect(() => ui.settle(invalid)).toThrow("safe integer");
  }
  ui.advance(32_000_000_000);
  expect(ui.hasText("1 kHz per channel · 32.000 s")).toBe(true);
});
