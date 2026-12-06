import { expect, test } from "bun:test";
import { mountNumberField } from "../generated";
import { combinations } from "../support/cases";
import { target } from "./fixtures";

const count = target("textbox", "Count");
const outside = target("button", "Outside");
const decrease = target("button", "Decrease Count");
const increase = target("button", "Increase Count");

test("number input routes arrows and canonicalizes when focus leaves", () => {
  const ui = mountNumberField(5);
  expect(ui.control(count).numericStep).toBe(0.5);
  ui.focus(count);
  ui.key("ArrowUp");
  expect(ui.numberFieldValue()).toBe(5.5);
  expect(ui.control(count).value).toBe("5.5");
  ui.typeText("x");
  expect(ui.control(count).value).toBe("5.5x");
  expect(ui.numberFieldValue()).toBe(5.5);
  ui.focus(outside);
  expect(ui.control(count).value).toBe("5.5");
  ui.focus(count);
  for (let i = 0; i < 20; i++) ui.key("ArrowDown");
  expect(ui.numberFieldValue()).toBe(0);
  expect(ui.control(count).value).toBe("0.0");
});

test("number input applies valid drafts immediately and canonicalizes on Enter", () => {
  const ui = mountNumberField(0.5);
  ui.focus(count);
  ui.key("End");
  ui.typeText("7");
  expect(ui.numberFieldValue()).toBe(0.6);
  expect(ui.control(count)).toMatchObject({
    value: "0.57",
    numericValue: 0.6,
    minNumericValue: 0,
    maxNumericValue: 10,
    numericStep: 0.5,
  });
  ui.key("Enter");
  expect(ui.control(count).value).toBe("0.6");
  ui.typeText("x");
  ui.key("Enter");
  expect(ui.control(count).value).toBe("0.6");
});

const edits = ["up", "decrease", "append-invalid", "blur"] as const;

test.each(combinations({ initial: [0.5, 9.5], first: edits, second: edits, third: edits }))(
  "number input for $initial: $first, $second, $third",
  ({ initial, first, second, third }) => {
    const sequence = [first, second, third];
    const ui = mountNumberField(initial);
    let value: number = initial;
    let draft = value.toFixed(1);
    for (const [step, edit] of sequence.entries()) {
      const context = `step ${step + 1} (${edit})`;
      switch (edit) {
        case "up":
          ui.focus(count);
          ui.key("ArrowUp");
          value = Math.min(value + 0.5, 10);
          draft = value.toFixed(1);
          break;
        case "append-invalid":
          ui.focus(count);
          ui.key("End");
          ui.typeText("x");
          draft += "x";
          break;
        case "decrease":
          if (value === 0) {
            expect(ui.control(decrease).disabled, context).toBe(true);
            continue;
          }
          ui.click(decrease);
          value -= 0.5;
          draft = value.toFixed(1);
          break;
        case "blur":
          ui.click(outside);
          draft = value.toFixed(1);
          break;
      }
      expect(ui.numberFieldValue(), context).toBe(value);
      expect(ui.control(count).value, context).toBe(draft);
      expect(ui.control(decrease).disabled, context).toBe(value === 0);
      expect(ui.control(increase).disabled, context).toBe(value === 10);
    }
  },
);
