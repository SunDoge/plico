import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { target } from "./fixtures";

test("Gallery component kit routes actions and updates the continuous-corner study", () => {
  const ui = mountRetainedGallery();
  ui.resize(1280, 1000);
  ui.click(target("treeitem", "Component kit"));
  const pin = target("button", "Pinned");
  for (const label of ["Next page", "Pinned", "Remove Rust", "Dismiss notification", "Clear filters"]) {
    ui.semanticClick(target("button", label));
  }
  expect(ui.hasText("Page 2 of 1,000,000,000")).toBe(true);
  expect(ui.control(pin).pressed).toBe("on");
  expect(ui.hasText("Filters cleared")).toBe(true);
  expect(ui.visible(target("button", "Remove Rust"))).toBe(false);
  expect(ui.hasText("Your changes were saved.")).toBe(false);

  ui.semanticClick(target("tab", "Corners"));
  ui.setNumericValue("Corner smoothing", 0.65);
  expect(ui.control(target("slider", "Corner smoothing")).numericValue).toBeCloseTo(0.65);
  expect(ui.hasText("Smoothing: 0.65")).toBe(true);
});
