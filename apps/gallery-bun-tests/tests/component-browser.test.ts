import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { target } from "./fixtures";

test("the desktop sidebar opens registered previews and searchable variants", () => {
  const ui = mountRetainedGallery();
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
  const ui = mountRetainedGallery();
  ui.resize(1120, 820);
  ui.click(target("button", "中文"));
  ui.click(target("treeitem", "组件浏览器"));
  expect(ui.control(target("combobox", "组件浏览器")).value).toBe("Loading indicators");
});

test.each([
  ["English", false, "Component browser"],
  ["Chinese", true, "组件浏览器"],
] as const)("the retained browser mounts and replaces registered previews (%s)", (_, chinese, label) => {
  const ui = mountRetainedGallery();
  ui.resize(1120, 820);
  if (chinese) ui.click(target("button", "中文"));
  const navigation = target("tree", chinese ? "导航" : "Navigation");
  ui.focus(navigation);
  const owner = ui.control(navigation).id;
  ui.click(target("treeitem", label));
  expect(ui.control(navigation)).toMatchObject({ id: owner, focused: true });
  const picker = target("combobox", label);
  expect(ui.control(picker).value).toBe("Loading indicators");
  expect(ui.controls("progressbar")).toHaveLength(29);
  ui.click(picker);
  ui.key("a", ["control"]);
  ui.typeText("Command palette / recent");
  ui.click(target("option", "Command palette / recent"));
  expect(ui.control(picker).value).toBe("Command palette / recent");
  expect(ui.visible(target("button", "Search recent files"))).toBe(true);
  expect(ui.controls("progressbar")).toHaveLength(0);
});

test("a searchable select filters options and commits the keyboard choice", () => {
  const ui = mountRetainedGallery();
  ui.resize(1120, 820);
  ui.click(target("treeitem", "Component browser"));
  const picker = target("combobox", "Component browser");
  ui.click(picker);
  ui.key("a", ["control"]);
  ui.typeText("Select / search");
  ui.click(target("option", "Select / search"));

  const fruit = target("combobox", "Fruit");
  ui.click(fruit);
  const search = target("textbox", "Search options");
  expect(ui.control(search).focused).toBe(true);
  ui.typeText("ple");
  expect(ui.visible(target("option", "Pear"))).toBe(false);
  expect(ui.visible(target("option", "Pineapple"))).toBe(true);
  ui.key("ArrowUp");
  ui.key("Enter");
  expect(ui.control(fruit)).toMatchObject({ value: "Pineapple", focused: true });
  expect(ui.visible(search)).toBe(false);
});
