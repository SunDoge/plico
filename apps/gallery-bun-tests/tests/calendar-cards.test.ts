import { expect, test } from "bun:test";
import { mountCalendarCard, mountCalendarCards } from "../generated";
import { target } from "./fixtures";

const button = (label: string) => target("button", label);

test("calendar range selection completes, reorders then restarts", () => {
  const ui = mountCalendarCard(2026, 10, true);
  ui.semanticClick(button("2026-10-08"));
  expect(ui.calendarCardState().rangeStart).toBe("2026-10-08");
  expect(ui.calendarCardState().rangeEnd).toBeUndefined();
  ui.semanticClick(button("2026-10-03"));
  expect(ui.calendarCardState()).toMatchObject({
    rangeStart: "2026-10-03",
    rangeEnd: "2026-10-08",
  });
  ui.semanticClick(button("2026-10-20"));
  expect(ui.calendarCardState().rangeStart).toBe("2026-10-20");
  expect(ui.calendarCardState().rangeEnd).toBeUndefined();
});

test("calendar navigation stays local to each card and keeps the date selection", () => {
  const ui = mountCalendarCards();
  ui.semanticClick({ ...button("2026-10-25"), occurrence: 0 });
  expect(ui.calendarCardsState()[0].selected).toBe("2026-10-25");
  ui.semanticClick({ ...button("Next month"), occurrence: 0 });
  const [single, range] = ui.calendarCardsState();
  expect(single).toMatchObject({ month: "2026-11-01", selected: "2026-10-25" });
  expect(range.month).toBe("2026-10-01");
  ui.semanticClick({ ...button("Next month"), occurrence: 1 });
  expect(ui.calendarCardsState().map((card) => card.month)).toEqual([
    "2026-11-01",
    "2026-11-01",
  ]);
});

test("calendar rejects the assistive Previous month action at year one", () => {
  const ui = mountCalendarCard(1, 1, true);
  const previous = button("Previous month");
  expect(ui.control(previous).disabled).toBe(true);
  expect(() => ui.semanticClick(previous)).toThrow("rejected");
  expect(ui.calendarCardState().month).toBe("0001-01-01");
});

test("outside-month cells select their real date", () => {
  const ui = mountCalendarCard(2026, 10, false);
  ui.semanticClick(button("2026-09-30"));
  expect(ui.calendarCardState().selected).toBe("2026-09-30");
});
