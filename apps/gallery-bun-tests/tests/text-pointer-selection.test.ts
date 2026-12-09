import { expect, test } from "bun:test";
import { mountTextArea } from "../generated";
import { findCaretHit, startFilenameEdit } from "../support/editor";
import { target } from "./fixtures";

const filename = target("textbox", "Edit text");
const notes = target("textbox", "Notes");

test("double-clicking a kana selects just that character, including on a Han boundary", () => {
  const ui = startFilenameEdit("漢カタカナ");
  const at = findCaretHit(ui, filename, 1, 3);
  ui.clickAt(...at);
  ui.clickAt(...at);
  expect(ui.control(filename).textSelection).toEqual([1, 2]);
  ui.typeText("あ");
  ui.key("Enter");
  expect(ui.filenameState().name).toBe("漢あタカナ");
});

test("double-click drag reverses by whole words around the initial punctuation run", () => {
  const ui = startFilenameEdit("one -!? 漢カタ");
  const left = findCaretHit(ui, filename, 1, 3);
  const middle = findCaretHit(ui, filename, 5, 3);
  const right = findCaretHit(ui, filename, 9, 3);
  ui.clickAt(...middle);
  ui.pressAt(...middle);
  expect(ui.control(filename).textSelection).toEqual([3, 8]);
  ui.movePointer(...right);
  expect(ui.control(filename).textSelection).toEqual([3, 10]);
  ui.movePointer(...left);
  expect(ui.control(filename).textSelection).toEqual([8, 0]);
  ui.releaseAt(...left);
  ui.typeText("文");
  expect(ui.control(filename).value).toBe("文漢カタ");
});

test("triple-clicking inside a soft-wrapped paragraph selects through the newline", () => {
  const ui = mountTextArea("");
  ui.focus(notes);
  ui.key("a", ["primary"]);
  const paragraph = "A longer first paragraph that wraps in the editor and has a newline.\n";
  ui.typeText(paragraph + "Next paragraph");
  ui.key("Home", ["primary"]);
  const { left, top } = ui.control(notes).bounds;
  for (let i = 0; i < 3; i++) ui.clickAt(left + 18, top + 26);
  expect(ui.control(notes).textSelection).toEqual([0, paragraph.length]);
  ui.typeText("Replaced ");
  expect(ui.control(notes).value).toBe("Replaced Next paragraph");
});

test("Shift-click extends from the caret for both named and coordinate clicks", () => {
  const name = "A short filename";
  const ui = startFilenameEdit(name);
  const { left, top, right, bottom } = ui.control(filename).bounds;
  const y = (top + bottom) / 2;
  ui.clickAt(left + 1, y);
  expect(ui.control(filename).textSelection).toEqual([0, 0]);

  ui.click(filename, ["shift"]);
  const selection = ui.control(filename).textSelection;
  expect(selection?.[0]).toBe(0);
  expect(selection?.[1]).toBeGreaterThan(0);

  ui.clickAt(right - 2, y, ["shift"]);
  expect(ui.control(filename).textSelection).toEqual([0, name.length]);
  ui.clickAt(left + 1, y);
  expect(ui.control(filename).textSelection).toEqual([0, 0]);
});
