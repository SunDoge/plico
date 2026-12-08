import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, radio } from "../tests/fixtures";
import { pixels } from "../support/pixels";

test("Material ink starts at the first press and fades after release", () => {
  const ui = mountRetainedPreview("mobile-floating-button");
  ui.click(radio("Material"));
  const box = ui.control(button("Add folder")).bounds;
  const y = Math.floor((box.top + box.bottom) / 2);
  const x = Math.ceil(box.left) + 8;
  const sample = () => {
    const frame = ui.screenshot();
    return [x, x + 34].map(px => pixels(frame, px, y, 1));
  };
  ui.movePointer(x, y);
  ui.settle();
  const resting = sample();
  ui.pressAt(x, y);
  const pressed = sample();
  ui.advance(30_000_000);
  const expanding = sample();
  expect(expanding[0]).not.toEqual(pressed[0]);
  expect(expanding[1]).toEqual(pressed[1]);
  ui.advance(225_000_000);
  expect(sample()[1]).not.toEqual(pressed[1]);
  ui.releaseAt(x, y);
  ui.advance(160_000_000);
  expect(sample()).toEqual(resting);
}, 15_000);

test("a custom ink surface anchors touch feedback and accepts keyboard activation", () => {
  const ui = mountRetainedPreview("mobile-ink");
  const surface = button("Ink surface");
  const box = ui.control(surface).bounds;
  const x = Math.floor(box.right) - 15;
  const y = Math.floor((box.top + box.bottom) / 2);
  const sample = () => {
    const frame = ui.screenshot();
    return [x, box.left + 16, box.right + 2].map(px => pixels(frame, Math.floor(px), y, 1));
  };
  ui.touchAt("down", x, y);
  const pressed = sample();
  ui.advance(30_000_000);
  const expanding = sample();
  expect(expanding[0]).not.toEqual(pressed[0]);
  expect(expanding[1]).toEqual(pressed[1]);
  ui.advance(225_000_000);
  expect(sample()[2]).toEqual(pressed[2]);
  ui.touchAt("up", x, y);
  expect(ui.hasText("Presses: 1")).toBe(true);
  ui.focus(surface);
  ui.key("Enter");
  expect(ui.hasText("Presses: 2")).toBe(true);
}, 15_000);
