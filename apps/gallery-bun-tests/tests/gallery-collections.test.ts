import { expect, test } from "bun:test";
import { button, mountGalleryPage, target } from "./fixtures";

test("the Gallery table keeps project selections through sorting, filtering and navigation", () => {
  const table = target("treeitem", "Data table");
  const ui = mountGalleryPage(table);
  const filter = target("textbox", "Filter projects");
  const router = target("checkbox", "Router");
  const accessible = target("checkbox", "Accessibility");
  const selectVisible = target("checkbox", "Select visible");
  const ownerHeader = ui.control(button("Owner")).bounds.left;
  const ownerCell = ui.controls("label").find(control => control.label === "Mina");
  expect(Math.abs(ownerHeader - ownerCell!.bounds.left)).toBeLessThan(0.5);
  const routerId = ui.control(router).id;
  expect(ui.control(router).bounds.top).toBeLessThan(ui.control(accessible).bounds.top);

  ui.click(button("Project"));
  expect(ui.control(accessible).bounds.top).toBeLessThan(ui.control(router).bounds.top);
  expect(ui.control(router).id).toBe(routerId);

  ui.click(filter);
  ui.typeText("Mina");
  expect(ui.hasText("2 / 6")).toBe(true);
  ui.click(selectVisible);
  expect(ui.control(router).checked).toBe("on");
  expect(ui.control(accessible).checked).toBe("on");
  expect(ui.hasText("2 selected")).toBe(true);

  ui.click(button("Clear filter"));
  ui.click(filter);
  ui.typeText("Arun");
  expect(ui.hasText("2 / 6")).toBe(true);
  expect(ui.visible(router)).toBe(false);
  expect(ui.control(selectVisible).checked).toBe("off");
  expect(ui.hasText("2 selected")).toBe(true);

  ui.click(target("treeitem", "Workspace"));
  ui.key("BrowserBack");
  expect(ui.control(filter).value).toBe("Arun");
  ui.click(button("Clear filter"));
  ui.focus(filter);
  ui.typeText("does not exist");
  expect(ui.hasText("No matching projects")).toBe(true);
  ui.click(button("Clear filter"));
  expect(ui.control(router).checked).toBe("on");
  ui.click(button("Clear selection"));
  expect(ui.control(router).checked).toBe("off");
  expect(ui.hasText("0 selected")).toBe(true);
});

test("Chinese status filtering and select-visible use the same rows", () => {
  const ui = mountGalleryPage("Data table");
  ui.click(button("中文"));
  ui.resize(640, 740);
  ui.focus(target("textbox", "筛选项目"));
  ui.typeText("审核中");
  expect(ui.visible(target("checkbox", "Resource cache"))).toBe(true);
  expect(ui.visible(target("checkbox", "Router"))).toBe(false);
  ui.semanticClick(target("checkbox", "选择当前结果"));
  ui.semanticClick(button("清除筛选"));
  expect(ui.hasText("2 项已选")).toBe(true);
});

test("the Gallery tree keeps selection when a folder is collapsed and never selects disabled rows", () => {
  const tree = target("treeitem", "Tree navigation");
  const ui = mountGalleryPage(tree);
  expect(ui.control(button("crates")).expanded).toBe(true);
  expect(ui.control(button("target (ignored)")).disabled).toBe(true);
  ui.click(button("plico-renderer"));
  expect(() => ui.semanticClick(button("target (ignored)"))).toThrow();
  expect(ui.control(button("plico-renderer")).selected).toBe(true);
  expect(ui.hasText("plico-renderer")).toBe(true);

  ui.click(button("Collapse crates"));
  expect(ui.control(button("crates")).expanded).toBe(false);
  expect(ui.visible(button("plico-renderer"))).toBe(false);
  expect(ui.hasText("plico-renderer")).toBe(true);
  ui.click(button("Expand all"));
  expect(ui.visible(button("launcher"))).toBe(true);
  expect(ui.visible(button("plico-renderer"))).toBe(true);

  ui.click(button("Collapse all"));
  expect(ui.visible(button("crates"))).toBe(false);
  expect(ui.visible(button("API service"))).toBe(true);

  ui.click(target("treeitem", "Workspace"));
  ui.click(tree);
  expect(ui.control(button("Plico")).expanded).toBe(false);
  expect(ui.hasText("plico-renderer")).toBe(true);

  ui.click(button("Expand all"));
  ui.click(button("Collapse apps"));
  ui.focus(button("Expand apps"));
  ui.key("Enter");
  ui.click(button("gallery"));
  ui.click(button("Background worker"));
  const expectIndependentSelections = () => {
    expect(ui.control(button("gallery")).selected).toBe(true);
    expect(ui.control(button("Background worker")).selected).toBe(true);
  };
  expectIndependentSelections();
  ui.click(target("treeitem", "Layout"));
  ui.key("BrowserBack");
  expectIndependentSelections();
});
