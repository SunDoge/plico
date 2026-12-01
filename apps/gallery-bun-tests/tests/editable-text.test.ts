import { heightOf } from "../support/geometry";
import { expect, test } from "bun:test";
import { mountEditableFilename } from "../generated";
import { target } from "./fixtures";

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
  ui.key("Tab");
  ui.settle();
  expect(ui.filenameState()).toMatchObject({ name: "封面.png", changes: 1 });
  expect(ui.control(other).focused).toBe(true);
  expect(ui.hasText("Edit text")).toBe(false);
});

test("Enter and Escape restore filename focus and report only committed changes", () => {
  const ui = mountEditableFilename(".gitignore");
  ui.key("Tab");
  ui.key("Space");
  expect(ui.hasText("Edit text")).toBe(false);
  ui.key("Enter");
  ui.typeText("discard");
  ui.key("Escape");
  ui.settle();
  expect(ui.control(label(".gitignore")).focused).toBe(true);
  expect(ui.filenameState().changes).toBe(0);
  ui.key("Enter");
  ui.typeText("ignore");
  ui.key("Enter");
  ui.settle();
  expect(ui.control(label("ignore")).focused).toBe(true);
  expect(ui.filenameState()).toMatchObject({ name: "ignore", changes: 1 });
  ui.key("Enter");
  ui.key("Enter");
  expect(ui.filenameState().changes).toBe(1);
});

test("Escape clears preedit before cancelling and another click can commit", () => {
  const ui = mountEditableFilename("Notes.md");
  ui.key("Tab");
  ui.key("Enter");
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
