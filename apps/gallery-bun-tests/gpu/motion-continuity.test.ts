import { expect, test } from "bun:test";
import { mountRetainedPreview, type TreeSession } from "../generated";
import { checkFrames, checkHandoff } from "../support/frames";
import { pixels } from "../support/pixels";
import { button, hz120, target } from "../tests/fixtures";

function underlinePixels(ui: Pick<TreeSession, "control" | "screenshot">) {
  const left = ui.control(target("tab", "Overview")).bounds;
  const right = ui.control(target("tab", "Activity")).bounds;
  const x = Math.ceil(left.left);
  const y = Math.floor(left.bottom - 1);
  return () => pixels(ui.screenshot(), x, y, Math.floor(right.right) - x);
}

test("tab underline survives a mid-flight reversal and lands on its original pixels", () => {
  const ui = mountRetainedPreview("tabs");
  const first = target("tab", "Overview");
  const next = target("tab", "Activity");
  const sample = underlinePixels(ui);
  const resting = sample();
  ui.click(next);
  ui.advance(60_000_000);
  expect(sample()).not.toEqual(resting);
  checkHandoff(sample, () => ui.click(first), (before, after) => expect(after).toEqual(before));
  checkFrames(ui, {contract: "tab underline remains visible", frames: 20, frameNs: hz120}, sample,
    (_, {value}) => {
      // The blue accent must remain visible somewhere along the strip.
      expect(value.some((r, i) => i % 4 === 0 && value[i + 2]! - r > 50)).toBe(true);
    });
  expect(sample()).toEqual(resting);
});

test("popover reverses twice without dropping its painted surface", () => {
  const ui = mountRetainedPreview("popover");
  const trigger = button("Quick settings");
  const panel = target("dialog", "Quick settings");
  ui.click(trigger);
  const box = ui.control(panel).bounds;
  const x = Math.ceil(box.left + 6);
  const y = Math.floor((box.top + box.bottom) / 2);
  const sample = () => pixels(ui.screenshot(), x, y, Math.floor(box.right) - x - 6);
  ui.advance(50_000_000);
  checkHandoff(sample, () => ui.key("Escape"), (before, after) => expect(after).toEqual(before));
  expect(ui.visible(panel)).toBe(false);
  const closing = sample();
  ui.advance(24_000_000);
  expect(sample()).not.toEqual(closing);
  checkHandoff(sample, () => ui.click(trigger), (before, after) => expect(after).toEqual(before));
  expect(ui.visible(panel)).toBe(true);
});

test("reduced motion paints the resting underline on the selection frame", () => {
  const ui = mountRetainedPreview("tabs");
  ui.setReducedMotion(true);
  const first = target("tab", "Overview");
  const next = target("tab", "Activity");
  const sample = underlinePixels(ui);
  const initial = sample();
  ui.click(next);
  const selected = sample();
  expect(selected).not.toEqual(initial);
  ui.advance(hz120);
  expect(sample()).toEqual(selected);
  ui.settle();
  expect(sample()).toEqual(selected);
  ui.click(first);
  expect(sample()).toEqual(initial);
});
