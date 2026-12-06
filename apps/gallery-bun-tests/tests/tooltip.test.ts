import { expect, test } from "bun:test";
import { mountPreview, mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { button, target } from "./fixtures";

test.each([
  { dialog: false, label: "Publish", reason: "Choose a destination to publish." },
  { dialog: true, label: "Print", reason: "Connect a printer first." },
])("disabled $label explains itself on hover and ignores activation", ({ dialog, label, reason }) => {
  const ui = mountRetainedPreview("tooltip");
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
  expect(ui.control(control).bounds).toEqual(disabled.bounds);
  expect(ui.control(tip).bounds.bottom).toBeLessThan(disabled.bounds.top);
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
  const ui = mountRetainedPreview("tooltip");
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

  const other = mountRetainedPreview("tooltip");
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

test.each([
  { name: "Settings", hint: "Workspace preferences", role: "button", child: "Appearance", key: "Enter" },
  { name: "Actions", hint: "Available commands", role: "menuitem", child: "Duplicate", key: "ArrowDown" },
])("$name suppresses its tooltip until focus or hover returns after closing", ({ name, hint, role, child, key }) => {
  const ui = mountRetainedPreview("tooltip--popup");
  const anchor = button(name);
  const tip = target("tooltip", hint);
  const item = target(role, child);
  ui.focus(anchor);
  expect(ui.visible(tip)).toBe(true);
  ui.key(key);
  ui.settle();
  expect(ui.visible(item)).toBe(true);
  expect(ui.visible(tip)).toBe(false);
  ui.key("Escape");
  ui.settle();
  expect(ui.control(anchor).focused).toBe(true);
  expect(ui.visible(tip)).toBe(false);
  ui.focus(button("First"));
  ui.focus(anchor);
  expect(ui.visible(tip)).toBe(true);

  const pointer = mountRetainedPreview("tooltip--popup");
  const anchorPoint = centerOf(pointer.control(anchor));
  pointer.movePointer(...anchorPoint);
  pointer.advance(600_000_000);
  expect(pointer.visible(tip)).toBe(true);
  pointer.clickAt(...anchorPoint);
  pointer.settle();
  pointer.movePointer(...centerOf(pointer.control(item)));
  pointer.movePointer(...anchorPoint);
  pointer.advance(700_000_000);
  expect(pointer.visible(tip)).toBe(false);
  pointer.key("Escape");
  pointer.settle();
  pointer.advance(700_000_000);
  expect(pointer.visible(tip)).toBe(false);
  pointer.movePointer(0, 0);
  pointer.movePointer(...anchorPoint);
  pointer.advance(600_000_000);
  expect(pointer.visible(tip)).toBe(true);
});

test.each(["cancel", "choose"])("native menu suppresses its keyboard tooltip through %s", (end) => {
  const ui = mountRetainedPreview("tooltip--popup");
  const anchor = button("Desktop actions");
  const tip = target("tooltip", "System commands");
  ui.focus(anchor);
  expect(ui.visible(tip)).toBe(true);
  ui.key("ArrowDown");
  expect(ui.menu()).toEqual(["Copy"]);
  expect(ui.visible(tip)).toBe(false);
  ui.focus(button("First"));
  ui.focus(anchor);
  expect(ui.visible(tip)).toBe(false);
  if (end === "choose") ui.chooseMenuItem(["Copy"]);
  else ui.closeMenu();
  expect(ui.visible(tip)).toBe(false);
  ui.focus(button("First"));
  ui.focus(anchor);
  expect(ui.visible(tip)).toBe(true);
});

test("native menu suppresses its pointer tooltip until a new hover after dismissal", () => {
  const ui = mountRetainedPreview("tooltip--popup");
  const anchor = button("Desktop actions");
  const tip = target("tooltip", "System commands");
  const point = centerOf(ui.control(anchor));
  ui.movePointer(...point);
  ui.advance(600_000_000);
  expect(ui.visible(tip)).toBe(true);
  ui.clickAt(...point);
  expect(ui.menu()).toEqual(["Copy"]);
  ui.movePointer(0, 0);
  ui.movePointer(...point);
  ui.advance(700_000_000);
  expect(ui.visible(tip)).toBe(false);
  ui.closeMenu();
  ui.advance(700_000_000);
  expect(ui.visible(tip)).toBe(false);
  ui.movePointer(0, 0);
  ui.movePointer(...point);
  ui.advance(600_000_000);
  expect(ui.visible(tip)).toBe(true);
});

test("Tab closes the canvas menu and one outside click opens the adjacent popover", () => {
  const ui = mountRetainedPreview("tooltip--popup");
  const actions = button("Actions");
  const settings = button("Settings");
  const originalBounds = ui.control(actions).bounds;
  ui.focus(actions);
  ui.key("ArrowDown");
  expect(ui.control(target("menuitem", "Duplicate")).focused).toBe(true);
  expect(ui.control(actions).bounds).toEqual(originalBounds);
  ui.key("Tab");
  expect(ui.visible(target("menu", "Actions"))).toBe(false);
  expect(ui.control(button("First")).focused).toBe(true);

  ui.click(actions);
  expect(ui.visible(target("menu", "Actions"))).toBe(true);
  ui.click(settings);
  expect(ui.visible(target("menu", "Actions"))).toBe(false);
  expect(ui.visible(target("dialog", "Settings"))).toBe(true);
});
