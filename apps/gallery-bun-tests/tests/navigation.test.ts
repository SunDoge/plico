import { expect, test } from "bun:test";
import { mountComponentBrowser, mountGallery, mountRetainedPreview } from "../generated";
import { checkFrames } from "../support/frames";
import { hz120, target } from "./fixtures";

test("radio selection follows its arrow navigation", () => {
  const ui = mountRetainedPreview("radio--sakuga-pop");
  const medium = target("radio", "Medium");
  const large = target("radio", "Large");
  ui.click(medium);
  expect(ui.control(medium).selected).toBe(true);
  ui.key("ArrowDown");
  expect(ui.control(large).selected).toBe(true);
  expect(ui.control(medium).selected).toBe(false);
});

test("tabs change the visible panel on click and arrow navigation", () => {
  const ui = mountRetainedPreview("tabs--sakuga-streak");
  const files = target("tab", "Files");
  expect(ui.control(target("tab", "Overview")).selected).toBe(true);
  ui.click(files);
  expect(ui.control(files).selected).toBe(true);
  expect(ui.visible(target("label", "Project files"))).toBe(true);
  ui.key("ArrowRight");
  expect(ui.control(target("tab", "Notes")).selected).toBe(true);
  expect(ui.visible(target("label", "Project notes"))).toBe(true);
});

test("virtual list mounts rows as the viewport scrolls", () => {
  const ui = mountRetainedPreview("virtual-list");
  const { left, top, right, bottom } = ui.control(
    target("label", "Build 1"),
  ).bounds;
  const later = target("label", "Build 20");
  expect(ui.hasText("Build 20")).toBe(false);
  ui.scroll((left + right) / 2, (top + bottom) / 2, 0, 570);
  ui.settle();
  const row = ui.control(later);
  expect(row.bounds.top).toBeCloseTo(top, 0);
});

test("tree supports keyboard disclosure and pointer selection", () => {
  const ui = mountRetainedPreview("tree");
  const folder = target("treeitem", "src");
  const file = target("treeitem", "widgets.rs");
  ui.focus(folder);
  expect(ui.control(folder).focused).toBe(true);
  ui.key("ArrowLeft");
  expect(ui.control(folder).expanded).toBe(false);
  expect(ui.visible(file)).toBe(false);
  ui.key("ArrowRight");
  expect(ui.control(folder).expanded).toBe(true);
  ui.click(file);
  expect(ui.control(file).selected).toBe(true);
});

test.each([
  ["current Gallery", mountGallery],
  ["retained shell", mountComponentBrowser],
] as const)("sidebar moves monotonically at 120 Hz and returns to its starting position (%s)", (_, mount) => {
  const ui = mount();
  ui.resize(1120, 820);
  const heading = target("label", "Workspace / Gallery");
  const toggle = target("button", "Toggle navigation");
  const headingX = () => ui.control(heading).bounds.left;

  const expanded = headingX();
  for (const direction of [-1, 1]) {
    const start = headingX();
    let movingFrames = 0;
    ui.click(toggle);
    checkFrames(
      ui,
      {
        contract: direction < 0 ? "sidebar collapse" : "sidebar expand",
        frames: 36,
        frameNs: hz120,
      },
      headingX,
      (previous, current) => {
        const delta = direction * (current.value - previous.value);
        expect(
          delta,
          `heading moved from ${previous.value} to ${current.value}`,
        ).toBeGreaterThanOrEqual(-0.01);
        if (delta > 0.01) movingFrames++;
      },
    );
    expect(movingFrames).toBeGreaterThan(1);
    ui.settle(hz120);
    expect(ui.framePending()).toBe(false);
    const travel = direction * (headingX() - start);
    expect(travel).toBeGreaterThan(159);
    expect(travel).toBeLessThan(161);
  }
  expect(headingX()).toBe(expanded);
});
