import { expect, test } from "bun:test";
import { mountRetainedPreview, previewNames, retainedPreviewNames } from "../generated";
import { checkFrames } from "../support/frames";
import { centerOf } from "../support/geometry";
import { target } from "./fixtures";

const slugs = previewNames();
const retained = new Set(retainedPreviewNames());

test("Gallery exposes preview slugs and variants", () => {
  expect(slugs).toContain("select--long-labels");
  expect(new Set(slugs).size).toBe(slugs.length);
  expect(() => mountRetainedPreview("missing-preview")).toThrow(
    "unknown retained Gallery preview",
  );
});

for (const slug of slugs) {
  test(`mounts preview ${slug}`, () => {
    expect(retained.has(slug)).toBe(true);
    expect(mountRetainedPreview(slug)).toBeDefined();
  });
}

test("progress advances monotonically with virtual time and completes", () => {
  const ui = mountRetainedPreview("progress--sakuga-storm");
  const progress = target("slider", "Upload completion");
  ui.click(target("button", "Play"));
  const value = () => ui.control(progress).numericValue ?? NaN;
  expect(value()).toBe(0);
  checkFrames(
    ui,
    { contract: "upload progress", frames: 210, frameNs: 17_000_000 },
    value,
    (previous, current) => {
      expect(current.value).toBeGreaterThanOrEqual(previous.value);
      expect(current.value).toBeLessThanOrEqual(1);
    },
  );
  expect(value()).toBe(1);
  expect(ui.visible(target("label", "Complete ✓"))).toBe(true);
});

test("retained button preview increments, resets, and ignores a disabled button", () => {
  const ui = mountRetainedPreview("button");
  const click = (label: string) => {
    ui.clickAt(...centerOf(ui.control(target("button", label))));
  };
  expect(ui.hasText("Count: 0")).toBe(true);
  click("Add one");
  click("Add one");
  expect(ui.hasText("Count: 2")).toBe(true);
  click("Unavailable");
  expect(ui.hasText("Count: 2")).toBe(true);
  click("Reset");
  expect(ui.hasText("Count: 0")).toBe(true);
});
