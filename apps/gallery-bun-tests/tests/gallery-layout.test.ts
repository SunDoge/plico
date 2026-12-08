import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { button, target } from "./fixtures";

test("the Gallery layout changes its grid tracks and animates only the flexible item", () => {
  const ui = mountRetainedGallery();
  ui.click(target("treeitem", "Layout"));
  const bounds = (label: string) => ui.control(target("label", label)).bounds;
  const navBefore = bounds("The remaining space").left;
  const leadBefore = bounds("flex-basis");
  const trailingBefore = bounds("auto margin");
  const footerBefore = bounds("grid spans · independent row / column gaps");

  ui.click(button("Animate layout"));
  expect(bounds("The remaining space").left - navBefore).toBeCloseTo(60);
  expect(bounds("flex-basis")).toEqual(leadBefore);
  ui.advance(80_000_000);
  expect(bounds("flex-basis").right).toBeGreaterThan(leadBefore.right);
  expect(bounds("flex-basis").right).toBeLessThan(leadBefore.right + 80);
  ui.settle();
  expect(bounds("flex-basis").right - leadBefore.right).toBeCloseTo(80);
  expect(bounds("auto margin")).toEqual(trailingBefore);
  expect(bounds("grid spans · independent row / column gaps")).toEqual(footerBefore);
});

test("the Gallery list keeps stable rows through a swap and virtualizes a distant scroll", () => {
  const ui = mountRetainedGallery();
  ui.click(target("treeitem", "Lists"));
  const second = target("label", "Record 00002");
  const third = target("label", "Record 00003");
  const before = [ui.control(second), ui.control(third)];
  ui.click(button("Swap rows 2 and 3"));
  expect(ui.control(second)).toMatchObject({ id: before[0]!.id, bounds: before[0]!.bounds });
  expect(ui.control(third)).toMatchObject({ id: before[1]!.id, bounds: before[1]!.bounds });
  ui.advance(80_000_000);
  expect(ui.control(second).bounds.top).toBeGreaterThan(before[0]!.bounds.top);
  expect(ui.control(second).bounds.top).toBeLessThan(before[1]!.bounds.top);
  ui.settle();
  expect(ui.control(second).bounds).toEqual(before[1]!.bounds);
  expect(ui.control(third).bounds).toEqual(before[0]!.bounds);

  const { left, top } = ui.control(second).bounds;
  ui.scroll(left + 5, top + 5, 0, 5000);
  const mounted = ui.controls("label").filter(({ label }) => label?.startsWith("Record "));
  expect(mounted.length).toBeLessThanOrEqual(12);
  expect(mounted.some(({ label }) => label === "Record 00141")).toBe(true);
  expect(mounted.some(({ label }) => label === second.label)).toBe(false);
});
