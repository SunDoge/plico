import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { button, target } from "./fixtures";

test("a replay starts at the displayed pose and still reaches all four keyframes", () => {
  const ui = mountRetainedPreview("keyframes");
  const x = () => centerOf(ui.control(target("group", "Moving card")))[0];
  const start = x();
  ui.advance(125_000_000);
  expect(x()).toBeCloseTo(start + 70, 1);
  const interrupted = x();
  ui.click(button("Replay the sequence"));
  expect(x()).toBeCloseTo(interrupted, 1);
  ui.advance(250_000_000);
  expect(x()).toBeCloseTo(start + 80, 1);
  ui.advance(400_000_000);
  expect(x()).toBeCloseTo(start + 32, 1);
  ui.advance(350_000_000);
  expect(x()).toBeCloseTo(start, 1);
});

test("reduced motion completes a sequence until an explicit replay", () => {
  const ui = mountRetainedPreview("keyframes");
  const x = () => centerOf(ui.control(target("group", "Moving card")))[0];
  const start = x();
  ui.advance(120_000_000);
  expect(x()).toBeGreaterThan(start);
  ui.setReducedMotion(true);
  expect(x()).toBeCloseTo(start, 1);
  ui.setReducedMotion(false);
  ui.advance(150_000_000);
  expect(x()).toBeCloseTo(start, 1);
  ui.click(button("Replay the sequence"));
  ui.advance(250_000_000);
  expect(x()).toBeCloseTo(start + 80, 1);
});

test("the Wind fade curve leads linear time and lands at the same endpoint", () => {
  const ui = mountRetainedPreview("keyframes--cubic-bezier");
  const x = (name: string) => centerOf(ui.control(target("group", name)))[0];
  const start = x("Linear");
  ui.advance(500_000_000);
  expect(x("Linear") - start).toBeCloseTo(74, 1);
  expect(x("Wind fade") - start).toBeCloseTo(148 * 0.684643, 1);
  ui.advance(500_000_000);
  expect(x("Wind fade")).toBeCloseTo(x("Linear"), 2);
  ui.click(button("Reverse direction"));
  ui.advance(500_000_000);
  expect(x("Wind fade")).toBeLessThan(x("Linear"));
  ui.advance(500_000_000);
  expect(x("Wind fade")).toBeCloseTo(start, 2);
});
