import { expect, test } from "bun:test";
import { mountDecimalField } from "../generated";
import { target } from "./fixtures";

const amount = target("textbox", "Amount");
const outside = target("button", "Outside");
const increase = target("button", "Increase Amount");
const reset = target("button", "Reset Amount");

test("exact decimal keeps an invalid draft on blur and steps beyond integer precision", () => {
  const ui = mountDecimalField("9007199254740992.01");
  ui.focus(amount);
  ui.key("a", ["primary"]);
  ui.typeText("1.005");
  ui.focus(outside);
  expect(ui.decimalFieldValue()).toBe("9007199254740992.01");
  expect(ui.control(amount)).toMatchObject({
    value: "1.005",
    invalid: true,
    relations: { description: "Use at most 2 decimal places" },
  });

  ui.click(increase);
  expect(ui.decimalFieldValue()).toBe("9007199254740992.02");
  expect(ui.control(amount)).toMatchObject({
    value: "9007199254740992.02",
    invalid: false,
  });
  ui.focus(amount);
  ui.key("ArrowUp");
  expect(ui.decimalFieldValue()).toBe("9007199254740992.03");
  expect(ui.control(increase).disabled).toBe(true);
  ui.key("ArrowUp");
  expect(ui.decimalFieldValue()).toBe("9007199254740992.03");
});

test("exact decimal normalizes groups on blur and accepts external replacement", () => {
  const ui = mountDecimalField("");
  ui.focus(amount);
  ui.typeText("1,234.5");
  expect(ui.decimalFieldValue()).toBe("1234.50");
  expect(ui.control(amount).value).toBe("1,234.5");
  ui.click(outside);
  expect(ui.control(amount).value).toBe("1234.50");

  ui.focus(amount);
  ui.key("a", ["primary"]);
  ui.typeText("-2.50");
  expect(ui.control(amount)).toMatchObject({
    value: "-2.50",
    invalid: true,
    relations: { description: "Enter 0.00 or more" },
  });
  ui.click(reset);
  expect(ui.decimalFieldValue()).toBe("55.50");
  expect(ui.control(amount)).toMatchObject({ value: "55.50", invalid: false });
});
