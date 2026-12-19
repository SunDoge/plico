import { keyTo } from "../support/interaction";
import { expect } from "bun:test";
import { target, testPreview } from "./fixtures";

testPreview("rating", "rating responds only to its own unmodified navigation shortcuts", (ui) => {
  const stars = target("slider", "Rating");
  keyTo(ui, "Tab", stars);
  for (const key of ["PageUp", "PageDown"]) {
    ui.key(key);
    expect(ui.control(stars).numericValue).toBe(3);
  }
  for (const modifier of ["shift", "alt", "control", "meta"] as const) {
    ui.key("ArrowDown", [modifier]);
    ui.key("Home", [modifier]);
    expect(ui.control(stars).numericValue).toBe(3);
  }
  ui.key("ArrowDown");
  expect(ui.control(stars).numericValue).toBe(2);
  ui.key("End");
  expect(ui.control(stars).numericValue).toBe(5);
  ui.key("Home");
  expect(ui.control(stars).numericValue).toBe(0);
});
