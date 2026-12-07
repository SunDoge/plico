import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

test("the 870 ms intro pauses, plays, reverses and restarts all tracks together", () => {
  const ui = mountRetainedPreview("timeline");
  const at = (ms: number) => expect(ui.hasText(`${ms} / 870 ms`)).toBe(true);
  at(0);
  ui.advance(300_000_000);
  at(300);
  ui.click(button("Pause"));
  ui.advance(200_000_000);
  at(300);
  ui.click(button("Play"));
  ui.advance(100_000_000);
  at(400);
  ui.click(button("Reverse"));
  ui.advance(100_000_000);
  at(300);
  ui.click(button("Restart"));
  at(870);
  ui.advance(900_000_000);
  at(0);
});

test("holding the scrubber seeks and releasing resumes from that position", () => {
  const ui = mountRetainedPreview("timeline");
  const seek = target("slider", "Playback position");
  const {left, top, right, bottom} = ui.control(seek).bounds;
  const x = (left + right) / 2, y = (top + bottom) / 2;
  ui.pressAt(x, y);
  ui.advance(100_000_000);
  const time = () => Number(ui.controls("label").find(c => c.label?.endsWith(" / 870 ms"))?.label?.split(" ")[0]);
  const held = time();
  expect(Math.abs(held - 435)).toBeLessThan(5);
  ui.advance(200_000_000);
  expect(time()).toBe(held);
  ui.releaseAt(x, y);
  ui.advance(100_000_000);
  expect(time()).toBeCloseTo(held + 100, 0);
});

test("rows start 90 ms apart while the card follows the folded landing curve", () => {
  const ui = mountRetainedPreview("timeline");
  const top = (name: string) => ui.control(target("label", name)).bounds.top;
  const pose = () => ["Plan", "Build", "Ship"].map(name => top(name) - top("A timeline"));
  ui.advance(450_000_000);
  const landing = top("A timeline");
  const start = pose();
  ui.advance(90_000_000);
  expect(landing - top("A timeline")).toBeCloseTo(8.75, 3);
  expect(pose()).toEqual([start[0] - 5.25, start[1], start[2]]);
  ui.advance(90_000_000);
  expect(landing - top("A timeline")).toBeCloseTo(10, 3);
  expect(pose()).toEqual([start[0] - 10.5, start[1] - 5.25, start[2]]);
  ui.advance(90_000_000);
  expect(landing - top("A timeline")).toBeCloseTo(8.75, 3);
  expect(pose()[2]).toBeCloseTo(start[2] - 5.25, 3);
});
