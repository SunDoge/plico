import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { pixels } from "../support/pixels";
import { button, target } from "../tests/fixtures";

test("the Gallery glass keeps its foreground interactive when motion and blur are disabled", () => {
  const ui = mountRetainedGallery();
  ui.click(target("treeitem", "Glass"));
  const backdrop = target("label", "SLOW RADIO");
  const original = ui.control(backdrop).bounds;
  ui.advance(400_000_000);
  expect(ui.control(backdrop).bounds).not.toEqual(original);

  ui.click(target("checkbox", "Move background"));
  ui.settle();
  const paused = ui.control(backdrop).bounds;
  const card = ui.control(target("label", "NOW PLAYING")).bounds;
  const material = () => pixels(ui.screenshot(), card.left - 24, card.top + 24, 280, 80);
  const blurred = material();
  ui.advance(400_000_000);
  expect(ui.control(backdrop).bounds).toEqual(paused);
  expect(material()).toEqual(blurred);

  ui.click(target("checkbox", "Blur background"));
  ui.settle();
  expect(material()).not.toEqual(blurred);
  ui.click(button("Save mix"));
  expect(ui.hasText("Saved to your mixes")).toBe(true);
  expect(ui.visible(button("Unsave"))).toBe(true);
}, 15_000);
