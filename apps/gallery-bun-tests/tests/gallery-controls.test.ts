import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { button, target } from "./fixtures";

const controls = target("treeitem", "Controls");
const workspace = target("treeitem", "Workspace");

test("the Gallery counter is shared with its nested menu and survives route changes", () => {
  const ui = mountRetainedGallery();
  ui.click(controls);
  const count = () => ui.controls("label")
    .find(({ label }) => label?.startsWith("Clicked "))?.label?.replace(/[\u2066-\u2069]/g, "");
  ui.click(button("Increment"));
  expect(count()).toBe("Clicked 1 times");

  ui.click(button("Quick settings"));
  ui.click(button("Actions"));
  ui.click(target("menuitem", "Increment count"));
  expect(count()).toBe("Clicked 2 times");
  expect(ui.visible(target("dialog", "Quick settings"))).toBe(true);

  ui.click(button("Done"));
  expect(ui.controls("dialog")).toHaveLength(0);
  ui.click(workspace);
  ui.click(controls);
  expect(count()).toBe("Clicked 2 times");
  ui.click(button("Reset"));
  expect(count()).toBe("Clicked 0 times");
});

test("the Gallery applies edited preferences only after explicit confirmation", () => {
  const ui = mountRetainedGallery();
  ui.click(controls);
  const notifications = target("switch", "Notifications");
  const editing = button("Edit preferences");
  const editId = ui.control(editing).id;
  expect(ui.control(notifications).checked).toBe("off");

  ui.click(editing);
  ui.click(target("checkbox", "Enable notifications"));
  ui.click(button("Save preferences"));
  expect(ui.controls("dialog").map(({ label }) => label)).toEqual(["Apply preferences?"]);
  ui.click(button("Keep editing"));
  expect(ui.controls("dialog").map(({ label }) => label)).toEqual(["Workspace preferences"]);
  ui.click(button("Cancel"));
  expect(ui.control(notifications).checked).toBe("off");

  ui.click(editing);
  ui.click(target("checkbox", "Enable notifications"));
  ui.click(button("Save preferences"));
  ui.click(button("Apply changes"));
  expect(ui.controls("dialog")).toHaveLength(0);
  expect(ui.control(editing)).toMatchObject({ id: editId, focused: true });
  expect(ui.control(notifications).checked).toBe("on");
  expect(ui.hasText("Notifications are enabled")).toBe(true);
});

test("the release selector and segmented controls share one channel", () => {
  const ui = mountRetainedGallery();
  ui.click(controls);
  ui.scroll(850, 660, 0, 500);
  const channel = target("combobox", "Channel");
  const coverage = target("progressbar", "Validation coverage");
  expect(ui.control(channel).value).toBe("Stable");
  ui.click(target("radio", "Nightly"));
  expect(ui.control(channel).value).toBe("Nightly");
  const details = button("Channel details");
  expect(ui.control(details).expanded).toBe(false);
  ui.focus(details);
  ui.key("Enter");
  expect(ui.control(details).expanded).toBe(true);
  expect(ui.control(coverage).numericValue).toBeCloseTo(0.4);
  ui.click(channel);
  ui.click(target("option", "Beta"));
  expect(ui.control(target("radio", "Beta")).checked).toBe("on");
  expect(ui.control(coverage).numericValue).toBeCloseTo(0.75);
  ui.click(details);
  expect(ui.control(details).expanded).toBe(false);
  expect(ui.visible(coverage)).toBe(false);
});

test("counter ignores disabled, outside, cancelled and secondary pointer activation", () => {
  const ui = mountRetainedGallery();
  ui.click(controls);
  const increment = button("Increment");
  const { left, top, right, bottom } = ui.control(increment).bounds;
  const x = (left + right) / 2;
  const y = (top + bottom) / 2;
  const count = () => ui.controls("label")
    .find(({ label }) => label?.startsWith("Clicked "))?.label?.replace(/[\u2066-\u2069]/g, "");
  const disabled = ui.control(button("Disabled"));
  expect(disabled.disabled).toBe(true);
  ui.clickAt((disabled.bounds.left + disabled.bounds.right) / 2,
    (disabled.bounds.top + disabled.bounds.bottom) / 2);
  ui.pressAt(x, y);
  ui.movePointer(2, 2);
  ui.releaseAt(2, 2);
  expect(count()).toBe("Clicked 0 times");
  ui.pressAt(x, y);
  ui.setWindowFocus(false);
  ui.setWindowFocus(true);
  ui.releaseAt(x, y);
  expect(count()).toBe("Clicked 0 times");
  ui.secondaryClick(increment);
  expect(count()).toBe("Clicked 0 times");
  ui.click(increment);
  expect(count()).toBe("Clicked 1 times");
});

test("keyboard traverses enabled controls and assistive activation updates preferences", () => {
  const ui = mountRetainedGallery();
  ui.click(controls);
  ui.focus(button("Increment"));
  ui.key("Enter");
  ui.key("Tab");
  expect(ui.control(button("Reset")).focused).toBe(true);
  ui.key("Tab");
  expect(ui.control(button("Quick settings")).focused).toBe(true);
  ui.key("Tab");
  const notifications = target("switch", "Notifications");
  expect(ui.control(notifications).focused).toBe(true);
  ui.key("Tab", ["shift"]);
  expect(ui.control(button("Quick settings")).focused).toBe(true);

  ui.semanticClick(notifications);
  expect(ui.control(notifications).checked).toBe("on");
  expect(ui.hasText("Notifications are enabled")).toBe(true);
  const saving = target("checkbox", "Save automatically");
  ui.focus(saving);
  ui.key("Space");
  expect(ui.control(saving).checked).toBe("on");

  const dark = target("switch", "Dark theme");
  const large = target("checkbox", "Large text");
  ui.focus(dark);
  ui.key("Space");
  expect(ui.control(dark).checked).toBe("on");
  ui.key("Tab");
  expect(ui.control(large).focused).toBe(true);
  ui.key("Space");
  expect(ui.control(large).checked).toBe("on");
});
