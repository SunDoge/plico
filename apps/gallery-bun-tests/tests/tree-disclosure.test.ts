import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { target } from "./fixtures";

test("pressing a disclosure focuses its row without selecting it", () => {
  const ui = mountRetainedPreview("tree");
  const folder = target("treeitem", "src");
  const file = target("treeitem", "lib.rs");
  ui.focus(file);
  const point = centerOf(ui.control(target("button", "Collapse")));
  ui.pressAt(...point);
  expect(ui.control(folder).focused).toBe(true);
  expect(ui.control(folder).selected).toBe(false);
  ui.releaseAt(...point);
  expect(ui.control(folder).expanded).toBe(false);
  expect(ui.control(folder).focused).toBe(true);
  ui.key("ArrowRight");
  expect(ui.control(folder).expanded).toBe(true);
  expect(ui.control(file).selected).toBe(true);
  ui.key("ArrowRight");
  expect(ui.control(file).focused).toBe(true);
});

test("the indentation of a tree row selects the item", () => {
  const ui = mountRetainedPreview("tree");
  const folder = ui.control(target("treeitem", "src"));
  const file = target("treeitem", "widgets.rs");
  const bounds = ui.control(file).bounds;
  expect(bounds.left).toBe(folder.bounds.left);
  ui.clickAt(bounds.left + 1, (bounds.top + bounds.bottom) / 2);
  expect(ui.control(file).selected).toBe(true);
  expect(ui.control(file).focused).toBe(true);
});

for (const slug of ["outline", "outline-table"]) {
  test(`${slug} consumes disclosure actions without selecting the branch`, () => {
    const ui = mountRetainedPreview(slug);
    const folder = target("treeitem", "src");
    const file = target("treeitem", "lib.rs");
    const point = centerOf(ui.control(target("button", "Collapse")));
    ui.pressAt(...point);
    expect(ui.control(folder).expanded).toBe(true);
    ui.releaseAt(...point);
    expect(ui.control(folder).expanded).toBe(false);
    expect(ui.control(folder).selected).toBe(false);
    expect(ui.visible(file)).toBe(false);
    ui.clickAt(...centerOf(ui.control(target("button", "Expand"))));
    expect(ui.control(folder).expanded).toBe(true);
    expect(ui.visible(file)).toBe(true);
  });
}
