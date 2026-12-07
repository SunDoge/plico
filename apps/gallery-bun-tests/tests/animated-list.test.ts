import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

test("adding and removing animate the surviving rows for 250 ms", () => {
  const ui = mountRetainedPreview("animated-list");
  const top = (id: number) => ui.control(target("label", "Item " + id)).bounds.top - ui.control(button("Add")).bounds.top;
  const start = top(1);
  ui.click(button("Add"));
  expect(top(1)).toBe(start);
  ui.advance(125_000_000);
  expect(top(1)).toBeCloseTo(start + 26, 1);
  ui.advance(125_000_000);
  expect(top(1)).toBeCloseTo(start + 52, 1);
  const remove = button("Remove item 4");
  ui.click(remove);
  ui.advance(125_000_000);
  expect(ui.control(remove).disabled).toBe(true);
  expect(top(1)).toBeCloseTo(start + 26, 1);
  ui.advance(125_000_000);
  expect(top(1)).toBeCloseTo(start, 1);
  expect(ui.controls("button").some(c => c.label === remove.label)).toBe(false);
});

test("shuffle always changes the order, sort restores it and empty lists recover", () => {
  const ui = mountRetainedPreview("animated-list");
  ui.setReducedMotion(true);
  const labels = () => ui.controls("label").filter(c => /^Item /.test(c.label ?? ""))
    .sort((a,b) => a.bounds.top - b.bounds.top).map(c => c.label);
  const initial = labels();
  for (let i = 0; i < 5; i++) {
    const before = labels();
    ui.click(button("Shuffle"));
    expect(labels()).not.toEqual(before);
  }
  ui.click(button("Sort"));
  expect(labels()).toEqual(initial);
  for (const id of [1, 2, 3]) ui.click(button("Remove item " + id));
  expect(ui.hasText("No items: add some.")).toBe(true);
  expect(ui.control(button("Shuffle")).disabled).toBe(true);
  expect(ui.control(button("Sort")).disabled).toBe(true);
  ui.click(button("Add"));
  expect(labels()).toEqual(["Item 4"]);
});
