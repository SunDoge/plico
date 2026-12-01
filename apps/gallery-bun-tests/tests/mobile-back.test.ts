import { expect, test } from "bun:test";
import { mountMobileBack, mountPreview } from "../generated";
import { button, target } from "./fixtures";

test("committed system back dismisses the sheet before router history, then yields to Android at the root", () => {
  const view = mountMobileBack();
  expect(view.systemBack()).toBe(false);
  view.click(button("View details"));
  view.click(button("Open options"));
  view.settle();
  expect(view.visible(target("dialog", "Options"))).toBe(true);
  expect(view.systemBack()).toBe(true);
  view.settle();
  expect(view.visible(target("dialog", "Options"))).toBe(false);
  expect(view.visible(button("Open options"))).toBe(true);
  expect(view.systemBack()).toBe(true);
  expect(view.visible(button("View details"))).toBe(true);
  expect(view.systemBack()).toBe(false);
});

test("a sheet requiring confirmation consumes system back without leaving the task", () => {
  const view = mountPreview("mobile-sheet");
  view.click(target("switch", "Require confirmation"));
  view.click(button("Open filters"));
  view.settle();
  expect(view.systemBack()).toBe(true);
  expect(view.visible(target("dialog", "Filters"))).toBe(true);
});
