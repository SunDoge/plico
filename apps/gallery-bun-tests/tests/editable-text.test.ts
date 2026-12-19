import { keyTo } from "../support/interaction";
import { centerOf, heightOf } from "../support/geometry";
import { expect, test } from "bun:test";
import { mountEditableFilename, mountRetainedPreview } from "../generated";
import { startFilenameEdit } from "../support/editor";
import { keyAndSettle, pressKeys, target } from "./fixtures";

const editor = target("textbox", "Edit text");
const other = target("button", "Other");
const label = (name: string) => target("label", name);

test("double-click edits only the filename stem and Tab commits without stealing focus", () => {
  const name = "表紙.snapshot.png";
  const ui = mountEditableFilename(name);
  ui.click(label(name));
  expect(ui.hasText("Edit text")).toBe(false);
  ui.advance(600_000_000);
  ui.click(label(name));
  expect(ui.hasText("Edit text")).toBe(false);
  ui.click(label(name));
  const input = ui.control(editor);
  expect(input.focused).toBe(true);
  expect(heightOf(input.bounds)).toBeGreaterThanOrEqual(20);
  ui.typeText("封面");
  expect(ui.filenameState().name).toBe(name);
  keyAndSettle(ui, "Tab");
  expect(ui.filenameState()).toMatchObject({ name: "封面.png", changes: 1 });
  expect(ui.control(other).focused).toBe(true);
  expect(ui.hasText("Edit text")).toBe(false);
});

test("Enter and Escape restore filename focus and report only committed changes", () => {
  const ui = mountEditableFilename(".gitignore");
  pressKeys(ui, "Tab", "Space");
  expect(ui.hasText("Edit text")).toBe(false);
  ui.key("Enter");
  ui.typeText("discard");
  keyAndSettle(ui, "Escape");
  expect(ui.control(label(".gitignore")).focused).toBe(true);
  expect(ui.filenameState().changes).toBe(0);
  ui.key("Enter");
  ui.typeText("ignore");
  keyAndSettle(ui, "Enter");
  expect(ui.control(label("ignore")).focused).toBe(true);
  expect(ui.filenameState()).toMatchObject({ name: "ignore", changes: 1 });
  pressKeys(ui, "Enter", "Enter");
  expect(ui.filenameState().changes).toBe(1);
});

test("Escape clears preedit before cancelling and another click can commit", () => {
  const ui = startFilenameEdit("Notes.md");
  ui.imePreedit("计划");
  ui.key("Escape");
  expect(ui.hasText("Edit text")).toBe(true);
  expect(ui.filenameState().changes).toBe(0);
  ui.typeText("Draft");
  ui.click(other);
  expect(ui.filenameState()).toEqual({
    name: "Draft.md",
    changes: 1,
    otherClicks: 1,
  });
  expect(ui.control(other).focused).toBe(true);
});

test("resting filename selects its enclosing card once and retains Enter-to-rename focus", () => {
  const ui = mountRetainedPreview("editable-text--card");
  ui.click(label("Notes"));
  expect(ui.hasText("Card selections: 1")).toBe(true);
  expect(ui.control(label("Notes")).focused).toBe(true);
  ui.key("Enter");
  ui.typeText("Plan");
  keyAndSettle(ui, "Enter");
  expect(ui.control(label("Plan")).focused).toBe(true);
  expect(ui.hasText("Card selections: 1")).toBe(true);
  ui.advance(1_000_000_000);
  ui.click(label("Plan"));
  ui.click(label("Plan"));
  expect(ui.control(editor).focused).toBe(true);
  expect(ui.hasText("Card selections: 2")).toBe(true);
});

test("clickable card handles passive content, keyboard activation and accessibility", () => {
  const ui = mountRetainedPreview("editable-text--card");
  const card = target("button", "Project card");
  ui.clickAt(...centerOf(ui.control(label("3 files"))));
  expect(ui.control(card).focused).toBe(true);
  expect(ui.hasText("Card selections: 1")).toBe(true);
  ui.key("Space");
  ui.semanticClick(card);
  expect(ui.hasText("Card selections: 3")).toBe(true);
  keyTo(ui, "Tab", label("Notes"));
});

test("standalone filename keeps its first click and uses the second for editing", () => {
  const ui = mountRetainedPreview("editable-text--card");
  ui.click(label("Loose note"));
  expect(ui.hasText("Standalone clicks: 1")).toBe(true);
  expect(ui.visible(editor)).toBe(false);
  ui.click(label("Loose note"));
  expect(ui.control(editor).focused).toBe(true);
  expect(ui.hasText("Standalone clicks: 1")).toBe(true);
  expect(ui.hasText("Card selections: 0")).toBe(true);
});
