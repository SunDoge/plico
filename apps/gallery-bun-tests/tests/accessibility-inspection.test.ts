import { expect, test } from "bun:test";
import { mountRetainedGallery, mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

test("bulk inspection follows modal isolation and the order of exposed buttons", () => {
  const ui = mountRetainedPreview("alert-dialog");
  const buttons = () => ui.controls("button").map(node => node.label);
  expect(buttons()).toEqual(["Archive project"]);
  ui.click(button("Archive project"));
  ui.settle();
  expect(buttons()).toEqual(["Cancel", "Archive"]);
  expect(ui.controls().filter(node => node.role === "button")).toEqual(ui.controls("button"));
  expect(ui.controls("dialog")).toEqual([]);
  expect(() => ui.controls("not-a-role")).toThrow();
  ui.click(button("Cancel"));
  ui.settle();
  expect(buttons()).toEqual(["Archive project"]);
});

test("an attached announcement channel drains new toast messages once", () => {
  const ui = mountRetainedPreview("toast");
  const save = button("Save project");
  ui.click(save);
  expect(ui.takeAnnouncements()).toEqual([]);
  ui.setAccessibilityEnabled(true);
  expect(ui.takeAnnouncements()).toEqual([]);
  ui.click(save);
  expect(ui.takeAnnouncements()).toEqual(["Project saved"]);
  ui.settle();
  expect(ui.takeAnnouncements()).toEqual([]);
  ui.setAccessibilityEnabled(false);
  ui.click(save);
  expect(ui.takeAnnouncements()).toEqual([]);
});

test("an inline alert exposes its full message without moving keyboard focus", () => {
  const ui = mountRetainedPreview("alert");
  const alerts = ui.controls("alert");
  expect(alerts).toHaveLength(1);
  expect(alerts[0]?.label).toBe("Storage is nearly full Free up space to continue uploading.");
  expect(alerts[0]?.focused).toBe(false);
});

test("sidebar navigation announces the destination once and preserves focus", () => {
  const ui = mountRetainedGallery();
  ui.resize(1120, 820);
  ui.setAccessibilityEnabled(true);
  const sidebar = target("tree", "Navigation");
  ui.focus(sidebar);
  const focused = ui.control(sidebar);
  expect(focused.focused).toBe(true);
  ui.click(target("treeitem", "Controls"));
  expect(ui.control(sidebar)).toMatchObject({ id: focused.id, focused: true });
  expect(ui.takeAnnouncements()).toEqual(["Controls"]);
  ui.settle();
  expect(ui.visible(button("Increment"))).toBe(true);
  expect(ui.takeAnnouncements()).toEqual([]);
});

test("the live log keeps earlier entries mounted as new messages arrive", () => {
  const ui = mountRetainedPreview("alert--activity-log");
  const log = target("log", "Upload activity");
  const initial = ui.control(log);
  expect(initial.children).toHaveLength(1);
  ui.setAccessibilityEnabled(true);
  expect(ui.takeAnnouncements()).toEqual([]);
  expect(ui.takeAlerts()).toEqual([]);

  const fail = button("Report upload failure");
  ui.click(fail);
  expect(ui.takeAlerts()).toEqual(["Upload failed Retry the upload."]);
  expect(ui.takeAnnouncements()).toEqual([]);
  ui.click(fail);
  expect(ui.takeAlerts()).toEqual([]);
  expect(ui.takeAnnouncements()).toEqual([]);

  for (const index of [1, 2]) {
    ui.click(button("Complete upload"));
    expect(ui.takeAnnouncements()).toEqual([`Upload ${index} complete`]);
    expect(ui.takeAlerts()).toEqual([]);
  }
  const current = ui.control(log);
  expect(current.id).toBe(initial.id);
  expect(current.children.slice(0, 1)).toEqual(initial.children);
  const labels = new Map(ui.controls("label").map(({ id, label }) => [id, label]));
  expect(current.children.map(id => labels.get(id))).toEqual(["Uploads ready", "Upload 1 complete", "Upload 2 complete"]);
});

test("the screen reader separates alert changes from appended log entries across frames", () => {
  const ui = mountRetainedPreview("alert--activity-log");
  const complete = button("Complete upload");
  const fail = button("Report upload failure");
  ui.click(complete);
  ui.setAccessibilityEnabled(true);
  expect(ui.takeAnnouncements()).toEqual([]);
  ui.click(fail);
  ui.click(fail);
  ui.click(complete);
  ui.click(complete);
  expect(ui.takeAnnouncements()).toEqual(["Upload 2 complete", "Upload 3 complete"]);
  expect(ui.takeAlerts()).toEqual(["Upload failed Retry the upload."]);
  ui.click(fail);
  expect(ui.takeAlerts()).toEqual(["Upload failed Retry the upload."]);
  ui.click(complete);
  ui.setAccessibilityEnabled(false);
  ui.click(fail);
  ui.setAccessibilityEnabled(true);
  expect(ui.takeAnnouncements()).toEqual([]);
  expect(ui.takeAlerts()).toEqual([]);
});

test("the find bar announces each changed match count in navigation order", () => {
  const ui = mountRetainedPreview("find-bar");
  ui.setAccessibilityEnabled(true);
  expect(ui.takeAnnouncements()).toEqual([]);
  ui.click(button("Next match"));
  ui.click(button("Previous match"));
  expect(ui.takeAnnouncements()).toEqual(["2 of 2", "1 of 2"]);
  const find = target("textbox", "Find");
  ui.focus(find);
  ui.key("Enter", ["shift"]);
  expect(ui.takeAnnouncements()).toEqual(["2 of 2"]);
  ui.focus(button("Previous match"));
  if (process.platform === "darwin") {
    ui.key("g", ["meta"]);
  } else {
    ui.key("F3");
  }
  expect(ui.takeAnnouncements()).toEqual(["1 of 2"]);
  expect(ui.control(button("Previous match")).focused).toBe(true);
  ui.settle();
  expect(ui.takeAnnouncements()).toEqual([]);
  expect(ui.takeAlerts()).toEqual([]);
});

test("Inspector switches between the element tree and frame diagnostics", () => {
  const ui = mountRetainedPreview("inspector");
  ui.click(target("tab", "Performance"));
  expect(ui.hasText("Content subtree")).toBe(true);
  expect(ui.hasText("Cached paint fragments")).toBe(true);
  const rtl = button("RTL");
  expect(ui.control(rtl).pressed).toBe("off");
  ui.click(rtl);
  expect(ui.control(rtl).pressed).toBe("on");
  ui.click(target("tab", "Issues"));
  expect(ui.hasText("No invalid layout bounds.")).toBe(true);
  const picker = button("Pick element");
  ui.click(picker);
  expect(ui.control(picker).pressed).toBe("on");
  expect(ui.visible(target("tree", "Elements"))).toBe(true);
  ui.click(picker);
  expect(ui.control(picker).pressed).toBe("off");
});

test("Inspector resizing preserves room for both panes and restores the chosen width", () => {
  const ui = mountRetainedPreview("inspector");
  ui.resize(900, 600);
  ui.settle();
  const divider = target("separator", "Inspector divider");
  const edge = () => ui.control(divider).bounds;
  const treeLeft = () => ui.control(target("tree", "Elements")).bounds.left;
  const drag = (dx: number) => {
    ui.dragBy("Inspector divider", dx, 0);
    ui.settle();
  };
  expect(edge().right - edge().left).toBe(6);
  const initial = treeLeft();
  drag(-80);
  expect(treeLeft()).toBe(initial - 80);
  ui.resize(500, 600);
  ui.settle();
  expect(treeLeft()).toBeLessThan(initial - 80);
  ui.resize(900, 600);
  ui.settle();
  expect(treeLeft()).toBe(initial - 80);
  drag(-800);
  expect(ui.control(divider).numericValue).toBe(160);
  drag(800);
  expect(treeLeft()).toBe(initial + 160);
});
