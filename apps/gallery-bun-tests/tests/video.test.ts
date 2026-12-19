import { expect } from "bun:test";
import { button, clickAndAdvance, pressKeys, target, testPreview } from "./fixtures";

const seek = target("slider", "Playback position");
const frame = target("img", "Moving waves");

testPreview("video", "video presents on schedule, holds its position on pause and seeks with the keyboard", (ui) => {
  const id = ui.control(frame).id;
  ui.advance(73_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.05);
  ui.advance(27_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.1);
  clickAndAdvance(ui, button("Pause"), 500_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.1);
  ui.focus(seek);
  pressKeys(ui, "Home", "ArrowRight");
  expect(ui.control(seek).numericValue).toBeCloseTo(0.05);
  clickAndAdvance(ui, button("Play"), 100_000_000);
  expect(ui.control(seek).numericValue).toBeCloseTo(0.15);
  expect(ui.control(frame).id).toBe(id);
});

testPreview("video", "the loop switch controls end of playback and Play replays a finished clip", (ui) => {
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
