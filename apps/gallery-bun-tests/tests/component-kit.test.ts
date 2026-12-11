import { expect, test } from "bun:test";
import { button, mountGalleryPage, radio, target } from "./fixtures";

test("Gallery component kit routes actions and updates the continuous-corner study", () => {
  const ui = mountGalleryPage("Component kit", [1280, 1000]);
  expect(ui.hasText("Your changes were saved.")).toBe(true);
  const pin = target("button", "Pinned");
  ui.semanticClick(button("Next page"));
  expect(ui.hasText("Page 2 of 1,000,000,000")).toBe(true);
  ui.semanticClick(pin);
  expect(ui.control(pin).pressed).toBe("on");
  ui.semanticClick(button("Remove Rust"));
  expect(ui.visible(button("Remove Rust"))).toBe(false);
  expect(ui.hasText("Rust")).toBe(false);
  ui.semanticClick(button("Dismiss notification"));
  expect(ui.hasText("Your changes were saved.")).toBe(false);
  ui.semanticClick(button("Clear filters"));
  expect(ui.hasText("Filters cleared")).toBe(true);

  ui.click(button("Reset examples"));
  expect(ui.hasText("Your changes were saved.")).toBe(true);
  expect(ui.hasText("Page 1 of 1,000,000,000")).toBe(true);
  ui.semanticClick(target("tab", "Corners"));
  expect(ui.hasText("Continuous corners")).toBe(true);
  ui.setNumericValue("Corner smoothing", 0.65);
  expect(ui.control(target("slider", "Corner smoothing")).numericValue).toBeCloseTo(0.65);
  expect(ui.hasText("Smoothing: 0.65")).toBe(true);
});

test("the CUI showcase exposes registration, release and coverage controls", () => {
  const ui = mountGalleryPage("CUI showcase", [1600, 1000]);
  for (const label of ["Add a runner", "November 2026", "Reviewers", "Build minutes"]) {
    expect(ui.hasText(label)).toBe(true);
  }

  ui.semanticClick(button("Show registration token"));
  expect(ui.hasText("ck_live_A7y3QZx92M")).toBe(true);
  ui.semanticClick(button("Hide registration token"));
  expect(ui.hasText("ck_live_A7y3QZx92M")).toBe(false);

  ui.click(button("14:00"));
  expect(ui.control(button("14:00")).selected).toBe(true);
  ui.semanticClick(radio("Public"));
  expect(ui.control(radio("Public")).checked).toBe("on");
  ui.setNumericValue("Fail below", 75);
  expect(ui.hasText("75%")).toBe(true);
});

test("the Sakuga page mounts the eleven studies and exposes the working checkbox", () => {
  const ui = mountGalleryPage("Sakuga VFX", [1600, 1000]);
  for (const label of [
    "Button", "Switch", "Slider", "Checkbox", "Radio", "Input",
    "Tabs", "Progress", "Rating", "Toast", "Tooltip",
  ]) {
    expect(ui.placedTextBounds(label)).toBeDefined();
  }
  const checkbox = target("checkbox", "Remember me");
  ui.semanticClick(checkbox);
  expect(ui.control(checkbox).checked).toBe("on");
});
