import { expect } from "bun:test";
import { keyTo } from "../support/interaction";
import { pressKeys, target, testPreview } from "./fixtures";

testPreview("time-input", "time input wraps hours, types into segments, and exposes numeric actions", (ui) => {
  const hour = target("spinbutton", "Start time hours");
  const minute = target("spinbutton", "Start time minutes");
  keyTo(ui, "Tab", hour);
  ui.setNumericValue("Start time hours", 23);
  ui.key("ArrowUp");
  expect(ui.control(hour).numericValue).toBe(0);
  ui.key("ArrowDown");
  expect(ui.control(hour).numericValue).toBe(23);
  pressKeys(ui, "1", "7");
  expect(ui.control(hour).numericValue).toBe(17);
  expect(ui.control(minute).focused).toBe(true);
  pressKeys(ui, "4", "2");
  expect(ui.control(minute).numericValue).toBe(42);
  keyTo(ui, "ArrowLeft", hour);
  keyTo(ui, "ArrowRight", minute);
});
