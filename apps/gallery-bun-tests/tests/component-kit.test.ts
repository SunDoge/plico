import { expect, test } from "bun:test";
import { mountGalleryComponentKit } from "../generated";
import { target } from "./fixtures";

test("Gallery component kit routes actions and updates the continuous-corner study", () => {
  const ui = mountGalleryComponentKit();
  for (const label of [
    "Next page",
    "Pinned",
    ui.componentKitState().removeRustLabel,
    "Dismiss notification",
    "Clear filters",
  ])
    ui.semanticClick(target("button", label));
  expect(ui.componentKitState()).toMatchObject({
    page: 2,
    pinned: true,
    cleared: true,
    tag: false,
    notice: false,
  });

  ui.semanticClick(target("tab", "Corners"));
  ui.setNumericValue("Corner smoothing", 0.65);
  expect(Math.abs(ui.componentKitState().smoothing - 0.65)).toBeLessThan(1e-6);
  const smoothing = ui.declaredCornerSmoothing(28);
  expect(smoothing).toContain(0);
  expect(smoothing.some((amount) => Math.abs(amount - 0.65) < 1e-6)).toBe(true);
});
