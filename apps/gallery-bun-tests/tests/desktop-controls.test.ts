import { expect } from "bun:test";
import { button, expectShown, expectHidden, pressKeys, target, testPreview } from "./fixtures";

testPreview("page-control", "pages follow pointer scrubbing and keyboard commands", (ui) => {
  const pages = target("slider", "Pages");
  const { left, right, top, bottom } = ui.control(pages).bounds;
  const y = (top + bottom) / 2;
  ui.drag(left + 7, y, right - 7, y);
  expectShown(ui, "Page 5 of 5");
  ui.key("ArrowLeft");
  expectShown(ui, "Page 4 of 5");
  ui.key("Home");
  expect(ui.control(pages).numericValue).toBe(1);
});

testPreview("gauge", "gauge retains its numeric range across discrete levels", (ui) => {
  ui.setNumericValue("Pressure", 9);
  expectShown(ui, "90%");
  expect(ui.control(target("meter", "Memory pressure")).numericValue).toBe(9);
});

testPreview("column-view", "browse and resize independent columns", (ui) => {
  ui.resize(640, 340);
  const divider = target("separator", "Column 1 width");
  ui.focus(divider);
  ui.key("ArrowRight");
  expect(ui.control(divider).numericValue).toBe(135);
  ui.click(target("treeitem", "Home"));
  expectShown(ui, "Travel.pdf");
  ui.click(target("treeitem", "Recipes"));
  expectShown(ui, "Recipes.pdf");
  expectHidden(ui, "Travel.pdf");
});

testPreview("path-control", "ancestor action survives path compression", (ui) => {
  ui.resize(280, 240);
  ui.settle();
  const { left, right } = ui.control(button("Documents")).bounds;
  expect(right - left).toBe(20);
  ui.click(button("Documents"));
  expectShown(ui, "Selected Documents");
  ui.click(button("Studio"));
  expectShown(ui, "Selected Studio");
  ui.click(button("Report.pdf"));
  expectShown(ui, "Selected Report.pdf");
});

testPreview("path-control--popup", "location menu dismisses without changing selection", (ui) => {
  ui.click(button("Location"));
  expectShown(ui, "Documents");
  ui.key("Escape");
  expectHidden(ui, "Documents");
  expectShown(ui, "Selected Report.pdf");
  ui.click(button("Location"));
  pressKeys(ui, "End", "Enter");
  expectShown(ui, "Selected Studio");
});

testPreview("image-well", "picture chooser supports keyboard activation", (ui) => {
  ui.focus(button("Choose picture"));
  ui.key("Enter");
  expectShown(ui, "Garden");
});

testPreview("help-button", "help exposes a descriptive name", (ui) => {
  ui.click(button("About private browsing"));
  expectShown(ui, "Visited pages stay out of History.");
});

testPreview("group-box", "group exposes its heading and independent choices", (ui) => {
  expectShown(ui, target("group", "Finder"));
  const files = target("checkbox", "Show file extensions");
  ui.click(files);
  expect(ui.control(files).checked).toBe("off");
});

testPreview("path-control", "narrow location uses a menu and restores the full path", (ui) => {
  ui.resize(160, 220);
  ui.settle();
  expectShown(ui, button("Location"));
  ui.resize(520, 220);
  ui.settle();
  expectShown(ui, button("Studio"), button("Documents"), button("Report.pdf"));
});
