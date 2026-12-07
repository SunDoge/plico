import { heightOf, widthOf } from "../support/geometry";
import { expect, test } from "bun:test";
import { mountMobileNavigation, mountPreview, mountRetainedPreview } from "../generated";
import { combinations } from "../support/cases";
import { button, radio, target } from "./fixtures";

for (const [look, height] of [["Cupertino", 49], ["Material", 80]] as const) {
  test(look + " bottom bar shares width and switches destinations by pointer and keyboard", () => {
    const ui = mountRetainedPreview("mobile-bottom-bar");
    ui.click(radio(look));
    const tabs = ["Folders", "Messages", "Archive"].map(label => target("tab", label));
    const [first, second, third] = tabs.map(tab => ui.control(tab).bounds);
    expect(heightOf(first)).toBeCloseTo(height);
    expect(second.left).toBeCloseTo(first.right);
    expect(third.left).toBeCloseTo(second.right);
    expect(Math.abs(widthOf(first) - widthOf(third))).toBeLessThanOrEqual(1);
    ui.click(tabs[1]);
    expect(ui.visible(target("heading", "Messages"))).toBe(true);
    ui.key("ArrowRight");
    expect(ui.control(tabs[2]).selected).toBe(true);
    expect(ui.visible(target("heading", "Archive"))).toBe(true);
  });
}

test("the top bar keeps its actions when the title expands", () => {
  const ui = mountRetainedPreview("mobile-top-bar");
  ui.click(button("Edit"));
  const title = target("heading", "Edit folders");
  const inline = ui.control(title).bounds;
  const action = button("Done");
  expect(inline.top).toBeLessThan(ui.control(action).bounds.bottom);
  ui.click(target("switch", "Large title"));
  const large = ui.control(title).bounds;
  expect(large.top).toBeGreaterThanOrEqual(ui.control(action).bounds.bottom);
  expect(heightOf(large)).toBeGreaterThan(heightOf(inline));
  ui.click(button("Back"));
  expect(ui.visible(target("heading", "Folders"))).toBe(true);
});

test("the bottom safe area extends the surface and keyboard dismissal restores selection", () => {
  const ui = mountMobileNavigation();
  const tab = target("tab", "Settings");
  ui.click(tab);
  ui.setSafeArea(31, 17, 24, 9);
  const bar = ui.control(target("tablist", "Destinations")).bounds;
  expect(bar.top).toBe(31);
  expect(bar.left).toBe(9);
  expect(bar.right).toBe(390 - 17);
  for (const inset of [0, 34, 120]) {
    ui.setSafeArea(0, 0, inset, 0);
    expect(ui.control(target("tablist", "Destinations")).bounds.bottom - ui.control(tab).bounds.bottom).toBeCloseTo(inset);
  }
  ui.setSafeArea(0, 0, 121, 0);
  expect(ui.visible(tab)).toBe(false);
  ui.setSafeArea(0, 0, 34, 0);
  expect(ui.control(tab).selected).toBe(true);
});

test("a narrow top bar centers the Cupertino title and aligns the Material title to the start", () => {
  const ui = mountRetainedPreview("mobile-top-bar");
  ui.resize(325, 440);
  const heading = target("heading", "Folders");
  const centered = ui.control(heading).bounds;
  const back = ui.control(button("Back")).bounds;
  const edit = ui.control(button("Edit")).bounds;
  expect(Math.abs((centered.left + centered.right - back.right - edit.left) / 2)).toBeLessThan(3);
  ui.click(radio("Material"));
  const leading = ui.control(heading).bounds;
  expect(leading.left - back.right).toBeGreaterThanOrEqual(4);
  expect(leading.left - back.right).toBeLessThan(8);
  expect(leading.right).toBeLessThan(edit.left);
});

test.each(combinations({
  look: ["Cupertino", "Material"],
  width: [320, 640],
}))("floating action keeps a square hit target and activates once ($look, width $width)", ({ look, width }) => {
  const ui = mountRetainedPreview("mobile-floating-button");
  ui.resize(width, 480);
  ui.click(radio(look));
  const action = button("Add folder");
  const box = ui.control(action).bounds;
  expect(widthOf(box)).toBeCloseTo(56);
  expect(heightOf(box)).toBeCloseTo(56);
  ui.click(action);
  expect(ui.hasText("Folders: 1")).toBe(true);
});

test("Material ink animates on contact and settles while the finger stays down", () => {
  const ui = mountRetainedPreview("mobile-floating-button");
  ui.click(radio("Material"));
  ui.settle();
  const { left, top } = ui.control(button("Add folder")).bounds;
  ui.pressAt(left + 15, top + 20);
  expect(ui.framePending()).toBe(true);
  ui.settle();
  expect(ui.framePending()).toBe(false);
  expect(ui.hasText("Folders: 0")).toBe(true);
  ui.releaseAt(left + 15, top + 20);
  expect(ui.framePending()).toBe(true);
  ui.settle();
  expect(ui.framePending()).toBe(false);
  expect(ui.hasText("Folders: 1")).toBe(true);
});

test("system edges inset normal content while a modal drawer covers the whole client area", () => {
  const ui = mountRetainedPreview("mobile-drawer");
  const open = button("Open drawer");
  ui.setSafeArea(31, 17, 24, 9);
  ui.click(open);
  ui.settle();
  const drawer = target("dialog", "Navigation");
  expect(ui.control(drawer).bounds.top).toBeCloseTo(0);
  expect(ui.control(button("Done")).bounds.top).toBeCloseTo(31);
  ui.setSafeArea(12, 0, 0, 0);
  expect(ui.control(button("Done")).bounds.top).toBeCloseTo(12);
  ui.click(button("Done"));
  ui.settle();
  expect(ui.visible(drawer)).toBe(false);
});
