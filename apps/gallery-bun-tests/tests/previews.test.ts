import { expect, test } from "bun:test";
import { mountPreview, previewNames } from "../generated";
import { target } from "./fixtures";

const slugs = previewNames();

test("Gallery exposes preview slugs and variants", () => {
  expect(slugs).toContain("select--long-labels");
  expect(new Set(slugs).size).toBe(slugs.length);
  expect(() => mountPreview("missing-preview")).toThrow(
    "unknown Gallery preview",
  );
});

for (const slug of slugs) {
  test(`mounts preview ${slug}`, () => {
    expect(mountPreview(slug)).toBeDefined();
  });
}

test("progress advances monotonically with virtual time and completes", () => {
  const ui = mountPreview("progress--sakuga-storm");
  const progress = target("slider", "Upload completion");
  ui.click(target("button", "Play"));
  let previous = ui.control(progress).numericValue ?? NaN;
  expect(previous).toBe(0);
  for (let frame = 0; frame < 210; frame++) {
    ui.advance(17_000_000);
    const current = ui.control(progress).numericValue ?? NaN;
    expect(current).toBeGreaterThanOrEqual(previous);
    expect(current).toBeLessThanOrEqual(1);
    previous = current;
  }
  expect(previous).toBe(1);
  expect(ui.visible(target("label", "Complete ✓"))).toBe(true);
});
