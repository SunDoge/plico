import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { button, target } from "./fixtures";

test.each([
  { dialog: false, label: "Publish", reason: "Choose a destination to publish." },
  { dialog: true, label: "Print", reason: "Connect a printer first." },
])("disabled $label explains itself on hover and ignores activation", ({ dialog, label, reason }) => {
  const ui = mountPreview("tooltip");
  if (dialog) {
    ui.click(button("Export"));
    ui.settle();
  }
  const control = button(label);
  const tip = target("tooltip", reason);
  const disabled = ui.control(control);
  expect(disabled.disabled).toBe(true);
  expect(disabled.describedBy).toContain(ui.control(tip).id);
  const point = centerOf(disabled);
  ui.movePointer(...point);
  ui.advance(599_000_000);
  expect(ui.visible(tip)).toBe(false);
  ui.advance(1_000_000);
  expect(ui.visible(tip)).toBe(true);
  ui.clickAt(...point);
  ui.advance(700_000_000);
  expect(ui.visible(tip)).toBe(false);
  expect(ui.control(control).focused).toBe(false);
  ui.movePointer(0, 0);
  ui.movePointer(...point);
  ui.advance(600_000_000);
  expect(ui.visible(tip)).toBe(true);
  ui.key("Escape");
  expect(ui.visible(tip)).toBe(false);
  if (dialog) {
    const panel = target("dialog", "Export project");
    expect(ui.visible(panel)).toBe(true);
    ui.key("Escape");
    ui.settle();
    expect(ui.visible(panel)).toBe(false);
  } else {
    ui.key("Tab");
    expect(ui.control(button("Export")).focused).toBe(true);
    ui.key("Tab");
    expect(ui.control(control).focused).toBe(false);
  }
});

test("pressing an unavailable menu item keeps its reason and menu open", () => {
  const ui = mountPreview("context-menu");
  ui.secondaryClick(button("Context menu target"));
  ui.settle();
  const row = target("menuitem", "Unavailable");
  const tip = target("tooltip", "Select a project first.");
  const point = centerOf(ui.control(row));
  ui.movePointer(...point);
  ui.advance(600_000_000);
  expect(ui.visible(tip)).toBe(true);
  ui.pressAt(...point);
  expect(ui.visible(tip)).toBe(true);
  ui.releaseAt(...point);
  expect(ui.visible(tip)).toBe(true);
  expect(ui.visible(row)).toBe(true);
  ui.key("Escape");
  expect(ui.visible(tip)).toBe(false);
  expect(ui.visible(row)).toBe(true);
  ui.key("Escape");
  ui.settle();
  expect(ui.visible(row)).toBe(false);
});

test("tooltip precedence follows anchor changes across keyboard and pointer input", () => {
  const ui = mountPreview("tooltip");
  const exporter = button("Export");
  const exportTip = target("tooltip", "Exports a copy of the current project.");
  const publishTip = target("tooltip", "Choose a destination to publish.");
  const [x, y] = centerOf(ui.control(button("Publish")));
  ui.focus(exporter);
  expect(ui.visible(exportTip)).toBe(true);
  ui.movePointer(x, y);
  expect(ui.visible(exportTip)).toBe(true);
  ui.movePointer(0, 0);
  ui.advance(16_000_000);
  ui.movePointer(x, y);
  expect(ui.visible(publishTip)).toBe(true);
  ui.key("Shift");
  expect(ui.visible(publishTip)).toBe(true);
  expect(ui.visible(exportTip)).toBe(false);

  const other = mountPreview("tooltip");
  other.movePointer(x, y);
  other.advance(600_000_000);
  expect(other.visible(publishTip)).toBe(true);
  other.focus(exporter);
  expect(other.visible(exportTip)).toBe(true);
  other.advance(16_000_000);
  other.movePointer(x + 1, y);
  expect(other.visible(exportTip)).toBe(true);
  expect(other.visible(publishTip)).toBe(false);
});
