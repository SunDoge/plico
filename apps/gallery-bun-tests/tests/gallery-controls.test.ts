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
  ui.click(button("Channel details"));
  expect(ui.control(coverage).numericValue).toBeCloseTo(0.4);
  ui.click(channel);
  ui.click(target("option", "Beta"));
  expect(ui.control(target("radio", "Beta")).checked).toBe("on");
  expect(ui.control(coverage).numericValue).toBeCloseTo(0.75);
});
