import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

const field = target("textbox", "Project name");

function editing(text: string) {
  const ui = mountRetainedPreview("text-input");
  ui.focus(field);
  ui.key("a", ["primary"]);
  ui.typeText(text);
  ui.key("Home");
  return ui;
}

test("ordinary arrows and selection collapse use the physical edges of an RTL paragraph", () => {
  const ui = editing("שלום");
  ui.key("ArrowLeft");
  expect(ui.control(field).textSelection).toEqual([1, 1]);
  ui.key("ArrowLeft", ["shift"]);
  expect(ui.control(field).textSelection).toEqual([1, 2]);
  ui.key("ArrowRight");
  expect(ui.control(field).textSelection).toEqual([1, 1]);
  ui.key("ArrowRight");
  expect(ui.control(field).textSelection).toEqual([0, 0]);
  ui.key("ArrowRight");
  expect(ui.control(field).textSelection).toEqual([0, 0]);
});

test("navigation retains the edge arrived at on both sides of a bidi run", () => {
  const ui = editing("abc אבג def");
  for (const byte of [1, 2, 3, 4, 6, 5, 4, 8]) {
    ui.key("ArrowRight");
    expect(ui.control(field).textSelection).toEqual([byte, byte]);
  }
  for (const byte of [7, 5, 6, 7, 3]) {
    ui.key("ArrowLeft");
    expect(ui.control(field).textSelection).toEqual([byte, byte]);
  }
});

test("replacing a visual selection keeps the unselected bidi gap; undo restores the same selection", () => {
  const ui = editing("abc אבג def");
  for (let i = 0; i < 5; i++) ui.key("ArrowRight");
  for (let i = 0; i < 3; i++) ui.key("ArrowRight", ["shift"]);
  ui.typeText("X");
  expect(ui.control(field).value).toBe("abc Xגdef");
  ui.key("z", ["primary"]);
  expect(ui.control(field).value).toBe("abc אבג def");
  ui.key("Backspace");
  expect(ui.control(field).value).toBe("abc גdef");
});

test("visual navigation crosses emoji and combining sequences as single graphemes", () => {
  const ui = editing("e\u0301👩‍💻x");
  ui.key("ArrowRight", ["shift"]);
  ui.key("ArrowRight", ["shift"]);
  ui.typeText("a");
  expect(ui.control(field).value).toBe("ax");
});

test("horizontal selection includes hard breaks and reaches the final empty paragraph", () => {
  const notes = target("textbox", "Notes");
  const ui = mountRetainedPreview("text-area");
  ui.focus(notes);
  ui.key("a", ["primary"]);
  ui.typeText("A\n\nB\n");
  ui.key("Home", ["primary"]);
  ui.key("ArrowRight");
  for (let i = 0; i < 4; i++) ui.key("ArrowRight", ["shift"]);
  expect(ui.control(notes).textSelection).toEqual([1, 5]);
  ui.typeText("!");
  expect(ui.control(notes).value).toBe("A!");
});

test("starting from either physical edge of the same logical offset follows the clicked side", () => {
  const ui = editing("abc אבג def");
  const { left, right, top, bottom } = ui.control(field).bounds;
  const y = (top + bottom) / 2;
  const afterRight = new Set<number>();
  // The widths of the fallback Hebrew font differ across supported engines.
  for (let x = left; x < right && afterRight.size < 2; x += 0.5) {
    ui.advance(1_000_000_000);
    ui.clickAt(x, y);
    if (ui.control(field).textSelection?.[0] !== 4) continue;
    ui.key("ArrowRight");
    afterRight.add(ui.control(field).textSelection![0]!);
  }
  expect([...afterRight].sort()).toEqual([6, 8]);
});
