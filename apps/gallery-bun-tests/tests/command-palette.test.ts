import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { button, target } from "./fixtures";

const opener = button("Open commands");
const field = target("combobox", "Search");
const option = (name: string) => target("option", name);

function open() {
  const ui = mountPreview("command-palette");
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
  const ui = mountPreview("command-palette--recent");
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
