import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { target } from "./fixtures";

test("select with long labels retains selection and restores focus", () => {
  const ui = mountRetainedPreview("select--long-labels");
  const channel = target("combobox", "Release channel");
  const candidate = "Release candidate with extended compatibility";
  const option = target("option", candidate);
  expect(ui.control(channel).expanded).toBe(false);
  ui.click(channel);
  expect(ui.control(channel).expanded).toBe(true);
  ui.settle();
  ui.click(option);
  expect(ui.control(channel).expanded).toBe(false);
  expect(ui.hasText(candidate)).toBe(true);
  ui.click(channel);
  ui.settle();
  expect(ui.control(option).selected).toBe(true);
  ui.key("Escape");
  expect(ui.control(channel).expanded).toBe(false);
  expect(ui.control(channel).focused).toBe(true);
});

test("popover preserves settings across reopening", () => {
  const ui = mountRetainedPreview("popover");
  const settings = target("button", "Quick settings");
  const notifications = target("switch", "Notifications");
  ui.click(settings);
  ui.settle();
  expect(ui.control(notifications).checked).toBe("on");
  ui.click(notifications);
  expect(ui.control(notifications).checked).toBe("off");
  ui.key("Escape");
  ui.settle();
  expect(ui.visible(notifications)).toBe(false);
  ui.click(settings);
  ui.settle();
  expect(ui.control(notifications).checked).toBe("off");
});

test("alert dialog supports cancellation and confirmation", () => {
  const ui = mountRetainedPreview("alert-dialog");
  const trigger = target("button", "Archive project");
  ui.click(trigger);
  ui.settle();
  expect(ui.hasText("You can restore it later.")).toBe(true);
  ui.click(target("button", "Cancel"));
  expect(ui.hasText("Cancelled")).toBe(true);
  ui.click(trigger);
  ui.settle();
  ui.click(target("button", "Archive"));
  expect(ui.hasText("Archived")).toBe(true);
});

test("context menu opens by pointer and keyboard", () => {
  const ui = mountRetainedPreview("context-menu");
  const anchor = target("button", "Context menu target");
  const duplicate = target("menuitem", "Duplicate");
  ui.secondaryClick(anchor);
  ui.settle();
  expect(ui.control(target("menuitem", "Unavailable")).disabled).toBe(true);
  ui.click(duplicate);
  expect(ui.hasText("Duplicated")).toBe(true);
  ui.focus(anchor);
  ui.key("F10", ["shift"]);
  ui.settle();
  expect(ui.visible(duplicate)).toBe(true);
});

test("tooltip stays visible during frames and dismisses on Escape", () => {
  const ui = mountRetainedPreview("tooltip--sakuga-speech");
  ui.resize(350, 278);
  const hint = target("tooltip", "Helpful hint!");
  expect(ui.visible(hint)).toBe(false);
  ui.hover("Help");
  for (let frame = 0; frame < 10; frame++) {
    ui.advance(16_000_000);
    expect(ui.visible(hint)).toBe(true);
  }
  ui.key("Escape");
  expect(ui.visible(hint)).toBe(false);
});

test("checkbox commits changes on click", () => {
  const ui = mountRetainedPreview("checkbox--sakuga-slash");
  const remember = target("checkbox", "Remember me");
  expect(ui.control(remember).checked).toBe("off");
  ui.click(remember);
  expect(ui.control(remember).checked).toBe("on");
});

test("one outside press moves from an open menu to a sibling popover", () => {
  const ui = mountRetainedPreview("liquid-overlays");
  const actions = target("button", "Actions");
  const settings = target("button", "Settings");
  const row = target("menuitem", "Duplicate");
  const menuPoint = centerOf(ui.control(actions));
  const settingsPoint = centerOf(ui.control(settings));

  ui.focus(actions);
  ui.key("Enter");
  ui.settle();
  expect(ui.visible(row)).toBe(true);
  ui.key("Escape");
  ui.settle();
  expect(ui.control(actions).focused).toBe(true);

  ui.clickAt(...menuPoint);
  ui.settle();
  ui.clickAt(...menuPoint);
  ui.settle();
  expect(ui.visible(row)).toBe(false);
  ui.clickAt(...menuPoint);
  ui.settle();
  expect(ui.visible(row)).toBe(true);
  ui.pressAt(...settingsPoint);
  expect(ui.control(settings).focused).toBe(true);
  expect(ui.control(actions).expanded).toBe(false);
  ui.releaseAt(...settingsPoint);
  ui.settle();
  expect(ui.hasText("Workspace settings")).toBe(true);

  ui.clickAt(...menuPoint);
  ui.settle();
  expect(ui.hasText("Workspace settings")).toBe(false);
  expect(ui.visible(row)).toBe(false);
});

test.each([
  { preview: "popover", label: "Quick settings", role: "dialog", content: target("switch", "Notifications") },
  { preview: "menu", label: "Actions", role: "menu", content: target("menuitem", "Duplicate") },
])("$preview removes its accessibility subtree throughout exit and restores it on reversal", ({ preview, label, role, content }) => {
  const ui = mountRetainedPreview(preview);
  const trigger = target("button", label);
  const panel = target(role, label);
  ui.focus(trigger);
  ui.key("Enter");
  ui.settle();
  const panelId = ui.control(panel).id;
  expect(ui.control(trigger).controls).toContain(panelId);
  expect(ui.visible(content)).toBe(true);

  ui.key("Escape");
  expect(ui.control(trigger).focused).toBe(true);
  expect(ui.control(trigger).expanded).toBe(false);
  expect(ui.control(trigger).controls).toEqual([]);
  for (const elapsed of [0, 16_000_000]) {
    ui.advance(elapsed);
    expect(ui.visible(panel)).toBe(false);
    expect(ui.visible(content)).toBe(false);
  }

  ui.key("Enter");
  expect(ui.control(panel).id).toBe(panelId);
  expect(ui.control(trigger).controls).toContain(panelId);
  expect(ui.visible(content)).toBe(true);
});
