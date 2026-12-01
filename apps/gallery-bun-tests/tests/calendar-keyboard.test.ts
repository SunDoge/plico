import { expect, test } from "bun:test";
import {
  mountCalendarBrowse,
  mountCalendarKeyboard,
  mountDateField,
} from "../generated";
import { target } from "./fixtures";

const button = (label: string) => target("button", label);
const january = target("table", "January 2026");
const february = target("table", "February 2026");
const birthday = button("Birthday");

test("calendar keyboard clamps February selection and uses one tab stop", () => {
  const ui = mountCalendarKeyboard(31, false);
  ui.key("Tab");
  const jan = ui.control(january);
  expect(jan.focused).toBe(true);
  expect(jan.activeDescendant).toBe(ui.control(button("2026-01-31")).id);
  ui.key("PageDown");
  expect(ui.calendarSelection()).toBe("2026-02-28");
  const feb = ui.control(february);
  const day = ui.control(button("2026-02-28"));
  expect(feb.id).toBe(jan.id);
  expect(feb.activeDescendant).toBe(day.id);
  expect(day.selected).toBe(true);

  for (const [key, selected] of [
    ["Home", "2026-02-01"],
    ["ArrowUp", "2026-01-25"],
    ["End", "2026-01-31"],
  ]) {
    ui.key(key);
    expect(ui.calendarSelection()).toBe(selected);
  }
  ui.key("Tab");
  expect(ui.control(button("After calendar")).focused).toBe(true);
});

test("calendar arrows follow the visual direction in RTL", () => {
  const ui = mountCalendarKeyboard(5, true);
  expect(ui.control(button("2026-01-06")).bounds.left).toBeLessThan(
    ui.control(button("2026-01-05")).bounds.left,
  );
  ui.key("Tab");
  ui.key("ArrowLeft");
  expect(ui.calendarSelection()).toBe("2026-01-06");
  ui.key("ArrowRight");
  expect(ui.calendarSelection()).toBe("2026-01-05");
});

test("date input browses without mutation and restores focus on commit or Escape", () => {
  const ui = mountDateField(31, 480);
  const trigger = ui.control(birthday);
  expect(trigger.popup).toBe("dialog");
  expect(trigger.value).toBe("2026-01-31");
  ui.key("Tab");
  ui.key("Enter");
  expect(ui.dateFieldState().open).toBe(true);
  expect(ui.control(january).focused).toBe(true);
  ui.key("PageDown");
  expect(ui.dateFieldState().day).toBe("2026-01-31");
  expect(ui.control(february).activeDescendant).toBe(
    ui.control(button("2026-02-28")).id,
  );
  ui.key("Enter");
  expect(ui.dateFieldState()).toEqual({ day: "2026-02-28", open: false });
  expect(ui.control(birthday)).toMatchObject({
    id: trigger.id,
    focused: true,
    value: "2026-02-28",
  });
  ui.key(" ");
  ui.key("PageUp");
  ui.key("Escape");
  expect(ui.dateFieldState()).toEqual({ day: "2026-02-28", open: false });
  expect(ui.control(birthday)).toMatchObject({ id: trigger.id, focused: true });
});

test("reopening the date field discards an unconfirmed day", () => {
  const ui = mountDateField(10, 800);
  ui.click(birthday);
  const field = ui.control(birthday).bounds;
  expect(ui.control(button("Next month")).bounds.right).toBeLessThan(
    (field.left + field.right) * 0.5,
  );
  ui.key("ArrowRight");
  ui.key("Escape");
  ui.key("Enter");
  expect(ui.control(january).activeDescendant).toBe(
    ui.control(button("2026-01-10")).id,
  );
  ui.key("Enter");
  expect(ui.dateFieldState().day).toBe("2026-01-10");
});

test("confirming the current day reports a choice without a value change", () => {
  const ui = mountCalendarBrowse();
  ui.key("Tab");
  ui.key("Enter");
  expect(ui.calendarBrowseState()).toEqual({ choices: 1, changes: 0 });
  ui.key("ArrowRight");
  expect(ui.calendarBrowseState()).toEqual({ choices: 1, changes: 0 });
  ui.key("Enter");
  expect(ui.calendarBrowseState()).toEqual({ choices: 2, changes: 1 });
});
