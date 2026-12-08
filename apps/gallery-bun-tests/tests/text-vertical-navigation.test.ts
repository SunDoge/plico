import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

const notes = target("textbox", "Notes");

function editor(value: string, column = 5) {
  const ui = mountRetainedPreview("text-area");
  ui.focus(notes);
  ui.key("a", ["primary"]);
  ui.typeText(value);
  ui.key("Home", ["primary"]);
  for (let i = 0; i < column; i++) ui.key("ArrowRight");
  return ui;
}

const threeLines = "MMMMMMMM\nx\nMMMMMMMM";

test("vertical movement restores the intended column after a shorter line", () => {
  const ui = editor(threeLines);
  ui.key("ArrowDown");
  expect(ui.control(notes).textSelection).toEqual([10, 10]);
  ui.key("ArrowDown");
  expect(ui.control(notes).textSelection).toEqual([16, 16]);
  ui.key("ArrowUp");
  ui.key("ArrowUp");
  expect(ui.control(notes).textSelection).toEqual([5, 5]);
});

test("Shift keeps the original anchor and movement past the document reaches its endpoints", () => {
  const ui = editor(threeLines);
  ui.key("ArrowUp", ["shift"]);
  expect(ui.control(notes).textSelection).toEqual([5, 0]);
  ui.key("ArrowDown", ["shift"]);
  ui.key("ArrowDown", ["shift"]);
  expect(ui.control(notes).textSelection).toEqual([5, 16]);
  ui.key("ArrowDown", ["shift"]);
  expect(ui.control(notes).textSelection).toEqual([5, threeLines.length]);
});

test("horizontal movement starts a fresh vertical column", () => {
  const ui = editor(threeLines);
  ui.key("ArrowDown");
  ui.key("ArrowLeft");
  ui.key("ArrowDown");
  expect(ui.control(notes).textSelection).toEqual([11, 11]);
});

test("reversing PageDown with PageUp recovers the column across short lines", () => {
  const value = ["MMMMMMMM", ...Array(16).fill("x"), "MMMMMMMM"].join("\n");
  const ui = editor(value);
  ui.key("PageDown", ["shift"]);
  const [, firstPage] = ui.control(notes).textSelection!;
  expect(firstPage).toBeGreaterThan(10);
  expect(firstPage).toBeLessThan(value.length - 8);
  ui.key("PageUp", ["shift"]);
  expect(ui.control(notes).textSelection).toEqual([5, 5]);
});
