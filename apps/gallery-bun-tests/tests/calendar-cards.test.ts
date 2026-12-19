import { expect, test } from "bun:test";
import { mountCalendarCard, mountCalendarCards, mountRetainedGallery } from "../generated";
import { button, clickEach, target } from "./fixtures";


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

test("the Gallery calendar keeps its months independent and closes the date picker after selection", () => {
  const ui = mountRetainedGallery();
  const calendar = target("treeitem", "Calendar");
  ui.click(calendar);
  const months = () => ui.controls("table").map(({ label }) => label);
  expect(months()).toEqual(["October 2026", "October 2026"]);
  ui.click({ ...button("Next month"), occurrence: 0 });
  expect(months()).toEqual(["November 2026", "October 2026"]);

  const opener = button("Pick a date");
  const id = ui.control(opener).id;
  ui.click(opener);
  expect(ui.visible(target("dialog", "Pick a date"))).toBe(true);
  ui.click({ ...button("October 2, 2026"), occurrence: 1 });
  expect(ui.controls("dialog")).toHaveLength(0);
  const selected = button("Oct 2, 2026");
  expect(ui.control(selected)).toMatchObject({ id, focused: true });
  ui.semanticClick(selected);
  expect(ui.visible(target("dialog", "Oct 2, 2026"))).toBe(true);
  ui.semanticClick({ ...button("October 2, 2026"), occurrence: 1 });
  expect(ui.controls("dialog")).toHaveLength(0);
  expect(ui.control(selected)).toMatchObject({ id, focused: true });

  clickEach(ui, target("treeitem", "Workspace"), calendar);
  expect(months()).toEqual(["November 2026", "October 2026"]);
  expect(ui.visible(selected)).toBe(true);
});
