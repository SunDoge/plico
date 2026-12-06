import { expect, test } from "bun:test";
import { mountCursorControls, mountScrollCursor, mountTextInput } from "../generated";
import { centerOf } from "../support/geometry";
import { target } from "./fixtures";

test("layout cursors respect child controls and do not intercept clicks", () => {
  const ui = mountCursorControls();
  for (const [x, y, expected] of [
    [160, 110, "Crosshair"],
    [45, 20, "Pointer"],
    [10, 10, "Wait"],
  ] as const) {
    ui.movePointer(x, y);
    expect(ui.pointerCursor()).toBe(expected);
  }
  ui.pressAt(10, 10);
  ui.releaseAt(10, 10);
  expect(ui.cursorControlClicks()).toBe(1);
  ui.movePointer(280, 180);
  expect(ui.pointerCursor()).toBe("Default");
});

test("the scrollbar owns the cursor until dragging ends", () => {
  const ui = mountScrollCursor();
  const content = target("label", "Start of content");
  const previousTop = ui.control(content).bounds.top;
  ui.movePointer(100, 30);
  expect(ui.pointerCursor()).toBe("Move");
  ui.movePointer(194, 30);
  expect(ui.pointerCursor()).toBe("Default");
  ui.pressAt(194, 30);
  ui.movePointer(100, 65);
  expect(ui.pointerCursor()).toBe("Default");
  expect(ui.control(content).bounds.top).toBeLessThan(previousTop - 40);
  ui.releaseAt(100, 65);
  expect(ui.pointerCursor()).toBe("Move");
});

test("clicking the track advances by one page without a drag", () => {
  const ui = mountScrollCursor();
  const content = target("label", "Start of content");
  const top = ui.control(content).bounds.top;
  ui.clickAt(194, 130);
  expect(ui.control(content).bounds.top).toBeCloseTo(top - 144, 0);
});

test("a text input requests the caret cursor", () => {
  const ui = mountTextInput("");
  ui.movePointer(...centerOf(ui.control(target("textbox", "Message"))));
  expect(ui.pointerCursor()).toBe("Text");
});
