import { expect, test } from "bun:test";
import {
  mountRetainedPreview,
  mountSlider,
  mountSwitch,
  mountTextInput,
  type SliderConfig,
} from "../generated";
import { target } from "./fixtures";

const slider = target("slider", "Volume");

test("slider accepts keys and pointer dragging", () => {
  const ui = mountRetainedPreview("slider--sakuga-speed");
  const value = () => ui.control(slider).numericValue;
  expect(value()).toBe(30);
  ui.key("Tab");
  ui.key("End");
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
  ui.key("End");
  ui.key("ArrowLeft");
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

const sliderCases: SliderConfig[] = [0, 50, 100].flatMap((initial) =>
  [1, 5, 12.5].flatMap((step) =>
    [false, true].flatMap((vertical) =>
      [false, true].flatMap((disabled) =>
        [120, 280].map((length) => ({
          initial,
          step,
          vertical,
          disabled,
          length,
        })),
      ),
    ),
  ),
);

for (const config of sliderCases) {
  test(`slider ${JSON.stringify(config)}`, () => {
    const ui = mountSlider(config);
    const state = () => ui.control(slider);
    const initial = state();
    const { left, top, right, bottom } = initial.bounds;
    expect(initial.numericValue).toBe(config.initial);
    expect(initial.disabled).toBe(config.disabled);
    expect(config.vertical ? bottom - top : right - left).toBe(config.length);

    const centerX = (left + right) / 2;
    const centerY = (top + bottom) / 2;
    if (config.vertical) ui.clickAt(centerX, top + 1);
    else ui.clickAt(right - 1, centerY);
    if (config.disabled) {
      ui.key("Tab");
      ui.key("End");
      expect(state().focused).toBe(false);
      expect(state().numericValue).toBe(config.initial);
      return;
    }

    expect(state().focused).toBe(true);
    expect(state().numericValue).toBe(100);
    const decrease = config.vertical ? "ArrowDown" : "ArrowLeft";
    ui.key(decrease);
    expect(state().numericValue).toBe(100 - config.step);
    ui.key("Home");
    ui.key(decrease);
    expect(state().numericValue).toBe(0);
  });
}

test("vertical slider tracks pointer capture outside both ends", () => {
  const ui = mountSlider({
    initial: 50,
    step: 5,
    vertical: true,
    disabled: false,
    length: 160,
  });
  const { left, right, top, bottom } = ui.control(slider).bounds;
  const x = (left + right) / 2;
  const center = (top + bottom) / 2;
  ui.drag(x, center, x, top - 20);
  expect(ui.control(slider).numericValue).toBe(100);
  ui.drag(x, center, x, bottom + 20);
  expect(ui.control(slider).numericValue).toBe(0);
});

test("slider exposes the same stepped value via scripted accessibility input", () => {
  const config = { initial: 24, step: 6, vertical: true, disabled: false, length: 160 };
  const ui = mountSlider(config);
  ui.setNumericValue("Volume", 83);
  expect(ui.control(slider).numericValue).toBe(84);
  ui.setNumericValue("Volume", 100);
  expect(ui.control(slider).numericValue).toBe(100);

  const disabled = mountSlider({ ...config, disabled: true });
  expect(() => disabled.setNumericValue("Volume", 83)).toThrow();
  expect(disabled.control(slider).numericValue).toBe(24);
});

for (const initial of [false, true]) {
  for (const disabled of [false, true]) {
    test(`switch initial=${initial} disabled=${disabled}`, () => {
      const ui = mountSwitch({ initial, disabled });
      const control = target("switch", "Notifications");
      const state = () => ui.control(control);
      expect(state().checked).toBe(initial ? "on" : "off");
      expect(state().disabled).toBe(disabled);
      const { left, top, right, bottom } = state().bounds;
      ui.clickAt((left + right) / 2, (top + bottom) / 2);
      expect(state().checked).toBe(
        (disabled ? initial : !initial) ? "on" : "off",
      );
    });
  }
}
