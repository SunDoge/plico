import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

const seek = target("slider", "Playback position");
const frame = target("img", "Moving waves");

test("video presents on schedule, holds its position on pause and seeks with the keyboard", () => {
  const ui = mountRetainedPreview("video");
  const id = ui.control(frame).id;
  ui.advance(73_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.05);
  ui.advance(27_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.1);
  ui.click(button("Pause"));
  ui.advance(500_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.1);
  ui.focus(seek);
  ui.key("Home");
  ui.key("ArrowRight");
  expect(ui.control(seek).numericValue).toBeCloseTo(0.05);
  ui.click(button("Play"));
  ui.advance(100_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.15);
  expect(ui.control(frame).id).toBe(id);
});

test("the loop switch controls end of playback and Play replays a finished clip", () => {
  const ui = mountRetainedPreview("video");
  ui.click(target("switch", "Loop"));
  ui.setNumericValue(seek.label, 2.35);
  ui.advance(50_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(2.4);
  expect(ui.control(button("Play"))).toBeDefined();
  ui.click(button("Play"));
  expect(ui.control(seek).numericValue).toBeCloseTo(0);
  ui.click(target("switch", "Loop"));
  ui.setNumericValue(seek.label, 2.35);
  ui.advance(100_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.05);
  expect(ui.control(button("Pause"))).toBeDefined();
});
