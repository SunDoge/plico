import { expect, test } from "bun:test";
import { mountTextInput } from "../generated";
import { pressKeys, target, testPreview } from "./fixtures";

const slider = target("slider", "Volume");

testPreview("slider--sakuga-speed", "slider accepts keys and pointer dragging", (ui) => {
  const value = () => ui.control(slider).numericValue;
  expect(value()).toBe(30);
  pressKeys(ui, "Tab", "End");
  expect(value()).toBe(100);
  ui.key("ArrowLeft");
  expect(value()).toBe(99);
  ui.key("Home");
  expect(value()).toBe(0);
  ui.dragBy("Volume", 200, 0);
  expect(value()).toBe(100);
});

test("text input edits and replaces a keyboard selection", () => {
  const ui = mountTextInput("");
  const input = target("textbox", "Message");
  ui.click(input);
  ui.typeText("Sakuga");
  ui.key("Home");
  ui.typeText("Hi ");
  expect(ui.control(input).value).toBe("Hi Sakuga");
  ui.key("a", ["primary"]);
  expect(ui.control(input).textSelection).toEqual([0, 9]);
  ui.typeText("Replacement");
  expect(ui.control(input).value).toBe("Replacement");
});

test("text input preserves grapheme selection through replacement and undo", () => {
  const ui = mountTextInput("A👩‍💻B");
  const input = target("textbox", "Message");
  ui.click(input);
  pressKeys(ui, "End", "ArrowLeft");
  ui.key("ArrowLeft", ["shift"]);
  expect(ui.control(input).textSelection).toEqual([4, 1]);
  ui.typeText("汉字");
  expect(ui.control(input).value).toBe("A汉字B");
  ui.key("z", ["primary"]);
  expect(ui.control(input).value).toBe("A👩‍💻B");
  expect(ui.control(input).textSelection).toEqual([4, 1]);
});

test("dragging across the retained text field selects its shaped contents", () => {
  const ui = mountTextInput("A👩‍💻B");
  const input = target("textbox", "Message");
  const { left, right, top, bottom } = ui.control(input).bounds;
  const y = (top + bottom) / 2;
  ui.drag(left + 2, y, right - 2, y);
  expect(ui.control(input).textSelection).toEqual([0, 5]);
  ui.typeText("Replacement");
  expect(ui.control(input).value).toBe("Replacement");
});
