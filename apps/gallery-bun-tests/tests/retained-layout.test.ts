import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

test("split divider shares one binding across pointer, keyboard and accessibility", () => {
  const ui = mountRetainedPreview("split-pane");
  ui.resize(640, 340);
  const handle = target("separator", "Divider");
  expect(ui.control(handle).numericValue).toBe(110);
  ui.focus(handle);
  ui.key("ArrowRight");
  expect(ui.control(handle).numericValue).toBe(120);
  ui.setNumericValue("Divider", 160);
  const moved = ui.control(handle);
  expect(moved.numericValue).toBe(160);
  const x = (moved.bounds.left + moved.bounds.right) / 2;
  const y = (moved.bounds.top + moved.bounds.bottom) / 2;
  ui.drag(x, y, x + 24, y);
  expect(ui.control(handle).numericValue).toBe(184);
  const latest = ui.control(handle).bounds;
  const resetX = (latest.left + latest.right) / 2;
  ui.clickAt(resetX, y);
  ui.clickAt(resetX, y);
  expect(ui.control(handle).numericValue).toBe(110);
});

test("a radio group roves while independent choice buttons keep their selected state", () => {
  const radios = mountRetainedPreview("radio");
  const radio = (label: string) => target("radio", label);
  radios.key("Tab");
  expect(radios.control(radio("Medium"))).toMatchObject({ checked: "on", focused: true });
  radios.key("ArrowDown");
  expect(radios.control(radio("Large"))).toMatchObject({ checked: "on", focused: true });
  expect(radios.control(radio("Medium")).checked).toBe("off");

  const choices = mountRetainedPreview("choice");
  choices.click(button("Nightly"));
  expect(choices.control(button("Nightly")).selected).toBe(true);
  expect(choices.control(button("Stable")).selected).toBeUndefined();
});

test("the Grid lays out two columns and the link responds to the keyboard", () => {
  const layout = mountRetainedPreview("layout");
  const sources = layout.placedTextBounds("Sources");
  const assets = layout.placedTextBounds("Assets");
  const logs = layout.placedTextBounds("Logs");
  expect(sources.top).toBe(assets.top);
  expect(sources.left).toBe(logs.left);
  expect(logs.top).toBeGreaterThan(sources.top);

  const link = mountRetainedPreview("link");
  link.key("Tab");
  expect(link.control(target("link", "Show project details")).focused).toBe(true);
  link.key("Enter");
  expect(link.hasText("A reusable Rust GUI framework.")).toBe(true);
});
