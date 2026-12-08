import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { keyTo } from "../support/interaction";
import { target } from "./fixtures";

test("time input wraps hours, types into segments, and exposes numeric actions", () => {
  const ui = mountRetainedPreview("time-input");
  const hour = target("spinbutton", "Start time hours");
  const minute = target("spinbutton", "Start time minutes");
  keyTo(ui, "Tab", hour);
  ui.setNumericValue("Start time hours", 23);
  ui.key("ArrowUp");
  expect(ui.control(hour).numericValue).toBe(0);
  ui.key("ArrowDown");
  expect(ui.control(hour).numericValue).toBe(23);
  ui.key("1");
  ui.key("7");
  expect(ui.control(hour).numericValue).toBe(17);
  expect(ui.control(minute).focused).toBe(true);
  ui.key("4");
  ui.key("2");
  expect(ui.control(minute).numericValue).toBe(42);
  keyTo(ui, "ArrowLeft", hour);
  keyTo(ui, "ArrowRight", minute);
});
