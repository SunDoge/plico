import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { button, radio, target } from "./fixtures";

const timeoutLine = "  let timeout = config.timeout;";

function mountDiffViewer() {
  const ui = mountRetainedGallery();
  ui.resize(1120, 740);
  ui.semanticClick(target("treeitem", "Diff viewer"));
  return ui;
}

test("the Diff viewer reveals unchanged context, selects a line, and reviews the patch", () => {
  const ui = mountDiffViewer();
  const unchanged = "This route remains unchanged.";
  const note = "Review the route checks before changing the timeout.";
  const added = "  let response = fetch(config.url);";
  expect(ui.hasText(timeoutLine)).toBe(true);
  expect(ui.hasText(unchanged)).toBe(false);

  const gap = ui.controls("button").find(({ label }) => label?.endsWith(" unchanged lines"));
  expect(gap).toBeDefined();
  ui.semanticClick(button(gap!.label!));
  expect(ui.hasText(unchanged)).toBe(true);
  const line = ui.controls().find(({ label }) => label === "Old line 5");
  expect(line).toBeDefined();
  ui.semanticClick(target(line!.role, line!.label!));
  expect(ui.hasText("Old lines 5–5")).toBe(true);

  ui.semanticClick(button("Resolve note"));
  expect(ui.hasText(note)).toBe(false);
  expect(ui.hasText(added)).toBe(true);
  ui.click(button("Keep"));
  expect(ui.hasText(added)).toBe(false);
});

test("the Diff viewer preserves source content in unified layout with wrapping", () => {
  const ui = mountDiffViewer();
  expect(ui.hasText(timeoutLine)).toBe(true);
  const wrap = target("checkbox", "Wrap lines");
  ui.semanticClick(wrap);
  expect(ui.control(wrap).checked).toBe("on");
  ui.semanticClick(radio("Unified"));
  expect(ui.control(radio("Unified")).selected).toBe(true);
  expect(ui.hasText(timeoutLine)).toBe(true);
});
