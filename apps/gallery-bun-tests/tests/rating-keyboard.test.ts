import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

test("rating responds only to its own unmodified navigation shortcuts", () => {
  const ui = mountRetainedPreview("rating");
  const stars = target("slider", "Rating");
  ui.key("Tab");
  expect(ui.control(stars).focused).toBe(true);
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
