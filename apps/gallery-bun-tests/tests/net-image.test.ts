import { expect } from "bun:test";
import { widthOf, heightOf } from "../support/geometry";
import { button, clickAndAdvance, target, testPreview } from "./fixtures";

testPreview("net-image", "network image keeps its accessible box and bounds decoded thumbnails", (ui) => {
  const photo = target("img", "Coast photograph");
  const thumbnail = target("img", "Coast thumbnail");
  const pending = ui.control(photo);
  expect(widthOf(pending)).toBe(192);
  expect(heightOf(pending)).toBe(100);
  expect(ui.visible(thumbnail)).toBe(false);
  for (const load of ["Load photo", "Use cached photo"]) {
    ui.click(button(load));
    expect(ui.control(photo).id).toBe(pending.id);
    expect(ui.control(photo).bounds).toEqual(pending.bounds);
    const preview = ui.control(thumbnail);
    expect([widthOf(preview), heightOf(preview)]).toEqual([32, 48]);
    ui.click(button("Clear"));
    expect(ui.visible(thumbnail)).toBe(false);
    expect(ui.control(photo).bounds).toEqual(pending.bounds);
  }
});

testPreview("net-image--vector", "network SVG preserves its intrinsic dimensions under a bitmap size limit", (ui) => {
  const logo = target("img", "Plico logo");
  const original = target("img", "Original logo");
  const pending = ui.control(logo);
  clickAndAdvance(ui, button("Load logo"), 180_000_000);
  const loaded = ui.control(logo);
  expect(loaded.id).toBe(pending.id);
  expect(loaded.bounds).toEqual(pending.bounds);
  expect([widthOf(loaded), heightOf(loaded)]).toEqual([160, 80]);
  const natural = ui.control(original);
  expect([widthOf(natural), heightOf(natural)]).toEqual([32, 32]);
});
