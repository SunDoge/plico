import { expect, test } from "bun:test";
import { mountRetainedGallery, type Target, type TreeSession } from "../generated";
import { mountGalleryPage, pressKeys, target } from "./fixtures";

function choosePreview(ui: TreeSession, picker: Target, label: string) {
  ui.click(picker);
  ui.key("a", ["control"]);
  ui.typeText(label);
  ui.click(target("option", label));
}

test.each([
  ["English pointer", false, false, "Component browser"],
  ["Chinese pointer", true, false, "组件浏览器"],
  ["English focused sidebar", false, true, "Component browser"],
  ["Chinese focused sidebar", true, true, "组件浏览器"],
] as const)("the retained browser mounts and replaces registered previews (%s)", (_, chinese, focusTree, label) => {
  const ui = mountRetainedGallery();
  if (chinese) ui.click(target("button", "中文"));
  const navigation = target("tree", chinese ? "导航" : "Navigation");
  if (focusTree) ui.focus(navigation);
  const owner = focusTree ? ui.control(navigation).id : undefined;
  ui.click(target("treeitem", label));
  if (focusTree) expect(ui.control(navigation)).toMatchObject({ id: owner, focused: true });
  const picker = target("combobox", label);
  expect(ui.control(picker).value).toBe("Loading indicators");
  expect(ui.controls("progressbar")).toHaveLength(29);
  choosePreview(ui, picker, "Command palette / recent");
  expect(ui.control(picker).value).toBe("Command palette / recent");
  expect(ui.visible(target("button", "Search recent files"))).toBe(true);
  expect(ui.controls("progressbar")).toHaveLength(0);
});

test("a searchable select filters options and commits the keyboard choice", () => {
  const ui = mountGalleryPage("Component browser");
  const picker = target("combobox", "Component browser");
  choosePreview(ui, picker, "Select / search");

  const fruit = target("combobox", "Fruit");
  ui.click(fruit);
  const search = target("textbox", "Search options");
  expect(ui.control(search).focused).toBe(true);
  ui.typeText("ple");
  expect(ui.visible(target("option", "Pear"))).toBe(false);
  expect(ui.visible(target("option", "Pineapple"))).toBe(true);
  pressKeys(ui, "ArrowUp", "Enter");
  expect(ui.control(fruit)).toMatchObject({ value: "Pineapple", focused: true });
  expect(ui.visible(search)).toBe(false);
});
