import { expect, test } from "bun:test";
import { mountCheckout, mountEditableFilename } from "../generated";
import { target } from "./fixtures";

const field = target("textbox", "Edit text");

function editor(value: string) {
  const ui = mountEditableFilename(value);
  ui.key("Tab");
  ui.key("Enter");
  return ui;
}

function composing() {
  const ui = editor("abOLDcd");
  ui.key("Home");
  ui.key("ArrowRight");
  ui.key("ArrowRight");
  for (let i = 0; i < 3; i++) ui.key("ArrowRight", ["shift"]);
  expect(ui.control(field).textSelection).toEqual([2, 5]);
  ui.imePreedit("仮😀");
  expect(ui.imeState()?.marked).toBeDefined();
  return ui;
}

test.each([1, 3, 6])("a pointer hit at character %d maps through the composed layout", (at) => {
  // Use the fully composed reference to find a hit independent of platform fallback fonts.
  const reference = editor("ab仮😀cd");
  const { left, right, top, bottom } = reference.control(field).bounds;
  const y = (top + bottom) / 2;
  let point: number | undefined;
  for (let x = left + 1; x < right; x += 2) {
    reference.clickAt(x, y);
    reference.advance(1_000_000_000);
    if (reference.control(field).textSelection?.[0] === at) {
      point = x;
      break;
    }
  }
  expect(point).toBeDefined();
  const ui = composing();
  ui.clickAt(point!, y);
  expect(ui.control(field).value).toBe("ab仮😀cd");
  expect(ui.control(field).textSelection).toEqual([at, at]);
  ui.imePreedit("");
  ui.imeCommit("仮😀");
  expect(ui.control(field).value).toBe("ab仮😀cd");
  expect(ui.control(field).textSelection).toEqual([at, at]);
});

test("a late replacement updates the original marked range, preserves the click and has one undo step", () => {
  const ui = composing();
  const { right, top, bottom } = ui.control(field).bounds;
  ui.clickAt(right - 2, (top + bottom) / 2);
  ui.imePreedit("");
  ui.advance(100_000_000);
  ui.imeCommit("確");
  expect(ui.control(field).value).toBe("ab確cd");
  expect(ui.control(field).textSelection).toEqual([5, 5]);
  ui.key("z", ["primary"]);
  expect(ui.control(field).value).toBe("abOLDcd");

  ui.key("End");
  ui.imePreedit("確");
  ui.imeCommit("確");
  expect(ui.control(field).value).toBe("abOLDcd確");
});

test.each(["仮😀", "次"])("a standalone direct commit of %s inserts at the clicked caret", (text) => {
  const ui = composing();
  const { right, top, bottom } = ui.control(field).bounds;
  ui.clickAt(right - 2, (top + bottom) / 2);
  ui.imeCommit(text);
  expect(ui.control(field).value).toBe("ab仮😀cd" + text);
});

test("another pointer press abandons any late candidate from the previous selection", () => {
  const ui = composing();
  const { left, right, top, bottom } = ui.control(field).bounds;
  const y = (top + bottom) / 2;
  ui.clickAt(right - 2, y);
  ui.imePreedit("");
  ui.clickAt(left + 1, y);
  ui.imeCommit("次");
  expect(ui.control(field).value).toBe("次ab仮😀cd");
});

test("leaving and refocusing the same editor never revives a pointer-confirmed composition", () => {
  const ui = mountCheckout();
  const card = target("textbox", "Card number");
  const search = target("textbox", "Find a receipt");
  ui.focus(card);
  ui.typeText("12");
  ui.imePreedit("3");
  const { right, top, bottom } = ui.control(card).bounds;
  ui.clickAt(right - 2, (top + bottom) / 2);
  ui.imePreedit("");
  ui.focus(search);
  ui.imeCommit("x");
  ui.focus(card);
  ui.imeCommit("4");
  expect(ui.checkoutState().search).toBe("x");
  expect(ui.checkoutState().card).toBe("1234");
});

test("a delayed independent result after an empty preedit cannot rewrite an old selection", () => {
  const ui = composing();
  const { right, top, bottom } = ui.control(field).bounds;
  ui.clickAt(right - 2, (top + bottom) / 2);
  ui.imePreedit("");
  ui.advance(1_000_000_000);
  ui.imeCommit("次");
  expect(ui.control(field).value).toBe("ab仮😀cd次");
});
