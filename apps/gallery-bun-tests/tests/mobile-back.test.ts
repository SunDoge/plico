import { expect, test } from "bun:test";
import { mountMobileBack, mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

test("committed system back dismisses the sheet before router history, then yields to Android at the root", () => {
  const view = mountMobileBack();
  expect(view.systemBack()).toBe(false);
  view.click(button("View details"));
  view.settle();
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
  const view = mountRetainedPreview("mobile-sheet");
  view.click(target("switch", "Require confirmation"));
  view.click(button("Open filters"));
  view.settle();
  expect(view.systemBack()).toBe(true);
  expect(view.visible(target("dialog", "Filters"))).toBe(true);
});

test("predictive back follows progress, settles a cancelled preview, and resumes on commit", () => {
  const view = mountMobileBack();
  const detail = button("Open options");
  expect(view.backGesture("started")).toBe(false);
  view.click(button("View details"));
  view.settle();
  const origin = view.control(detail).bounds.left;
  const left = () => view.control(detail).bounds.left - origin;
  expect(view.backGesture("progress", 1)).toBe(false);
  expect(view.backGesture("started")).toBe(true);
  expect(left()).toBeCloseTo(0);
  expect(view.backGesture("progress", 0.5)).toBe(true);
  expect(left()).toBeCloseTo(390 * 0.35 * 0.5);
  expect(view.visible(button("View details"))).toBe(false);
  expect(view.backGesture("cancelled")).toBe(true);
  expect(view.backGesture("progress", 1)).toBe(false);
  view.advance(100_000_000);
  expect(left()).toBeGreaterThan(0);
  expect(left()).toBeLessThan(390 * 0.35 * 0.5);
  view.settle();
  expect(left()).toBeCloseTo(0);
  view.click(detail);
  view.settle();
  expect(view.backGesture("started")).toBe(false);
  expect(view.systemBack()).toBe(true);
  view.settle();
  expect(view.backGesture("started")).toBe(true);
  expect(view.backGesture("progress", 1)).toBe(true);
  expect(left()).toBeCloseTo(390 * 0.35);
  expect(view.systemBack()).toBe(true);
  const incoming = button("View details");
  expect(view.control(incoming).bounds.left).toBeCloseTo(origin - 390 * 0.3 * 0.65);
  view.settle();
  expect(view.control(incoming).bounds.left).toBeCloseTo(origin);
  expect(view.backGesture("started")).toBe(false);
});

test("predictive progress respects logical direction and explicit transition policy", () => {
  for (const fade of [false, true]) {
    const view = mountMobileBack(true, fade);
    view.click(button("View details"));
    view.settle();
    const detail = button("Open options");
    const origin = view.control(detail).bounds.left;
    expect(view.backGesture("started")).toBe(!fade);
    expect(view.backGesture("progress", 0.5)).toBe(!fade);
    expect(view.control(detail).bounds.left).toBeCloseTo(origin - (fade ? 0 : 68.25));
  }
});

test("turning on reduced motion while previewing restores the page and preserves back navigation", () => {
  const view = mountMobileBack();
  view.click(button("View details"));
  view.settle();
  expect(view.backGesture("started")).toBe(true);
  expect(view.backGesture("progress", 1)).toBe(true);
  view.setReducedMotion(true);
  expect(view.control(button("Open options")).bounds.left).toBeCloseTo(0);
  expect(view.backGesture("started")).toBe(false);
  expect(view.systemBack()).toBe(true);
  expect(view.visible(button("View details"))).toBe(true);
});
