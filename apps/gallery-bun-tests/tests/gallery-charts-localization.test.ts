import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { button, mountGalleryPage, radio, target } from "./fixtures";

test("the Gallery mounts the chart cards and retains the selected month across navigation", () => {
  const charts = target("treeitem", "Charts");
  const ui = mountGalleryPage(charts);
  const captions = [
    "Sales", "Live data", "Visits by source", "Weight and fuel use",
    "Users by platform", "Latency across orders of magnitude", "Signed changes around zero",
  ];
  const labels = new Set(ui.controls("label").map(({ label }) => label));
  expect(captions.every(label => labels.has(label))).toBe(true);

  const month = button("Jan");
  const { bounds, describedBy } = ui.control(month);
  expect(bounds.right - bounds.left).toBeGreaterThan(8);
  expect(bounds.bottom - bounds.top).toBeGreaterThan(16);
  expect(describedBy).toHaveLength(1);
  const caption = () => ui.controls("label").find(({ label }) => label?.startsWith("Jan:"))?.label;
  ui.click(month);
  const original = caption();
  expect(original).toMatch(/^Jan: \$/);
  const resting = ui.control(month);
  ui.click(button("Shuffle"));
  expect(ui.control(month)).toMatchObject({ id: resting.id, bounds: resting.bounds });
  ui.advance(100_000_000);
  expect(ui.control(month).bounds).not.toEqual(resting.bounds);
  const changed = caption();
  expect(changed).toMatch(/^Jan: \$/);
  expect(changed).not.toEqual(original);
  ui.click(target("treeitem", "Workspace"));
  ui.click(charts);
  expect(caption()).toBe(changed);

  const live = target("group", "Live samples");
  ui.focus(live);
  ui.key("End");
  expect(ui.control(live).value).toMatch(/^0 s ago/);
  ui.key("Escape");
  expect(ui.control(live).value ?? null).toBeNull();

  ui.semanticClick(radio("Shares"));
  expect(ui.controls("label").filter(({ label }) => label === "100%").length)
    .toBeGreaterThanOrEqual(2);
});

test("the Gallery localizes the surrounding page while the nested calendar stays English", () => {
  const ui = mountRetainedGallery();
  ui.scroll(112, 680, 0, 120);
  ui.advance(300_000_000);
  ui.click(target("treeitem", "Localization"));
  expect(ui.hasText("Formatted number")).toBe(true);
  expect(ui.hasText("1,234,567")).toBe(true);
  expect(ui.visible(target("table", "November 2026"))).toBe(true);

  ui.click(button("中文"));
  expect(ui.hasText("国际化")).toBe(true);
  expect(ui.hasText("独立的英文作用域")).toBe(true);
  expect(ui.visible(target("table", "November 2026"))).toBe(true);
  ui.click(button("增加一条"));
  const message = () => ui.controls("label")
    .find(({ label }) => label?.endsWith("条消息"))?.label?.replace(/[\u2066-\u2069]/g, "");
  expect(message()).toBe("2 条消息");
  ui.click(button("Next month"));
  expect(ui.visible(target("table", "December 2026"))).toBe(true);
});
