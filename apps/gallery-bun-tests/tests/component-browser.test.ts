import { expect, test } from "bun:test";
import { mountGallery } from "../generated";
import { target } from "./fixtures";

test("the desktop sidebar opens registered previews and searchable variants", () => {
  const ui = mountGallery();
  ui.resize(1120, 820);
  ui.click(target("treeitem", "Component browser"));
  const picker = target("combobox", "Component browser");
  expect(ui.control(picker).value).toBe("Loading indicators");
  expect(ui.controls("progressbar")).toHaveLength(29);
  ui.click(picker);
  ui.key("a", ["control"]);
  ui.typeText("Command palette / recent");
  ui.click(target("option", "Command palette / recent"));
  expect(ui.visible(target("button", "Search recent files"))).toBe(true);
  expect(ui.controls("progressbar")).toHaveLength(0);
});

test("the Chinese Gallery exposes the component browser in its sidebar", () => {
  const ui = mountGallery();
  ui.resize(1120, 820);
  ui.click(target("button", "中文"));
  ui.click(target("treeitem", "组件浏览器"));
  expect(ui.control(target("combobox", "组件浏览器")).value).toBe("Loading indicators");
});
