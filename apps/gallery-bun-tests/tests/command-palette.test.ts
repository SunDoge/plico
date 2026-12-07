import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

const opener = button("Open commands");
const field = target("combobox", "Search");
const option = (name: string) => target("option", name);

function open() {
  const ui = mountRetainedPreview("command-palette");
  ui.click(opener);
  ui.settle();
  expect(ui.control(field).focused).toBe(true);
  return ui;
}

test.each([
  ["side", "Side", "side"],
  ["nav panel", "Show Sidebar", "sidebar"],
  ["Wsrch", "Workspace Search", "search"],
  ["Σ", "Ὀδυσσεύς", "omega"],
])("searching %s ranks a title or keyword match and dispatches its ID", (query, title, id) => {
  const ui = open();
  ui.typeText(query);
  expect(ui.control(field).activeDescendant).toBe(ui.control(option(title)).id);
  ui.key("Enter");
  ui.settle();
  expect(ui.hasText("Executed " + id)).toBe(true);
  expect(ui.control(opener).focused).toBe(true);
  ui.click(opener);
  ui.settle();
  expect(ui.control(field).value).toBe("");
  expect(ui.control(option("Show Sidebar")).selected).toBe(true);
});

test("pages through enabled commands without wrapping and reveals virtual rows", () => {
  const ui = open();
  expect(ui.control(field).controls).toEqual([ui.control(target("listbox", "Search")).id]);
  expect(ui.control(option("Show Sidebar")).relations?.description).toBe("Show the navigation pane");
  expect(ui.control(option("Close workspace")).disabled).toBe(true);
  expect(ui.visible(option("Open file 32"))).toBe(false);
  ui.key("ArrowUp");
  expect(ui.control(option("Show Sidebar")).selected).toBe(true);
  ui.key("ArrowDown");
  expect(ui.control(option("Workspace Search")).selected).toBe(true);
  for (let i = 0; i < 6; i++) ui.key("PageDown");
  expect(ui.control(option("Open file 32")).selected).toBe(true);
  ui.key("PageUp");
  expect(ui.control(option("Open file 24")).selected).toBe(true);
  ui.click(option("Open file 24"));
  ui.settle();
  expect(ui.hasText("Executed file-24")).toBe(true);
});

test("empty and disabled results cannot execute and Escape restores the opener", () => {
  const ui = open();
  ui.typeText("close");
  expect(ui.control(field).activeDescendant).toBeUndefined();
  ui.key("Enter");
  expect(ui.visible(field)).toBe(true);
  ui.typeText("XXXXXX");
  expect(ui.hasText("No results")).toBe(true);
  ui.key("Escape");
  ui.settle();
  expect(ui.visible(field)).toBe(false);
  expect(ui.control(opener).focused).toBe(true);
});

test("an arriving command preserves keyboard selection by ID in the localized palette", () => {
  const ui = mountRetainedPreview("command-palette--recent");
  ui.click(target("radio", "简体中文"));
  ui.click(button("Search recent files"));
  ui.settle();
  const search = target("combobox", "搜索");
  ui.key("ArrowDown");
  const selected = ui.control(search).activeDescendant;
  expect(selected).toBe(ui.control(option("Notes")).id);
  ui.advance(2_200_000_000);
  expect(ui.visible(option("Inbox"))).toBe(true);
  expect(ui.control(search).activeDescendant).toBe(selected);
  ui.typeText("missing");
  expect(ui.hasText("没有结果")).toBe(true);
  ui.key("Escape");
  ui.settle();
  expect(ui.control(button("Search recent files")).focused).toBe(true);
});

test("a backdrop click dismisses without dispatch", () => {
  const ui = open();
  ui.clickAt(2, 2);
  ui.settle();
  expect(ui.visible(field)).toBe(false);
  expect(ui.control(opener).focused).toBe(true);
});

test("changing the Gallery text size reanchors the selected command at the top", () => {
  const ui = open();
  const list = target("listbox", "Search");
  ui.key("PageDown");
  ui.key("PageDown");
  const selected = option("Open file 13");
  expect(ui.control(selected).selected).toBe(true);
  expect(ui.control(selected).bounds.top).toBeGreaterThan(ui.control(list).bounds.top + 100);
  for (const large of [true, false]) {
    ui.setGalleryLargeText(large);
    ui.settle();
    expect(ui.control(field).activeDescendant).toBe(ui.control(selected).id);
    expect(Math.abs(ui.control(selected).bounds.top - ui.control(list).bounds.top)).toBeLessThanOrEqual(0.5);
  }
});

test("reanchoring clamps at the last command and leaves subsequent scrolling alone", () => {
  const ui = open();
  const list = target("listbox", "Search");
  for (let page = 0; page < 6; page++) ui.key("PageDown");
  ui.setGalleryLargeText(true);
  ui.settle();
  const last = option("Open file 32");
  const viewport = ui.control(list).bounds;
  expect(ui.control(last).selected).toBe(true);
  expect(ui.control(last).bounds.bottom).toBeCloseTo(viewport.bottom, 0);
  ui.scroll((viewport.left + viewport.right) / 2, viewport.top + 80, 0, -240);
  ui.settle();
  const earlier = ui.control(option("Open file 23")).bounds;
  expect(earlier.top).toBeGreaterThanOrEqual(viewport.top);
  expect(earlier.bottom).toBeLessThanOrEqual(viewport.bottom);
  ui.key("Escape");
  ui.settle();
  ui.click(opener);
  ui.settle();
  expect(ui.control(option("Show Sidebar")).bounds.top).toBeCloseTo(ui.control(list).bounds.top, 0);
});
