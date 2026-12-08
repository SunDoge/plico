import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { drag } from "../support/interaction";

test("tasks move between columns, with Escape and outside releases preserving placement", () => {
  const ui = mountRetainedPreview("drag-area--task-board");
  ui.resize(640, 400);
  ui.settle();
  const point = (label: string) => centerOf(ui.placedTextBounds(label));
  const task = () => point("Write the docs");
  const halfway = (point("To do")[0] + point("Done")[0]) / 2;
  expect(task()[0]).toBeLessThan(halfway);
  drag(ui, task(), point("Done"), { frames: 4, beforeRelease: () => ui.key("Escape") });
  expect(task()[0]).toBeLessThan(halfway);
  drag(ui, task(), [1, 1], { frames: 4 });
  expect(task()[0]).toBeLessThan(halfway);
  for (const destination of ["Done", "To do"]) {
    drag(ui, task(), point(destination), { frames: 4 });
    ui.settle();
    expect(task()[0] > halfway).toBe(destination === "Done");
  }
});

test.each([360, 640])("an empty task column accepts a drop at %ipx", width => {
  const ui = mountRetainedPreview("drag-area--task-board");
  ui.resize(width, 440);
  ui.settle();
  const point = (text: string) => centerOf(ui.placedTextBounds(text));
  const halfway = (point("To do")[0] + point("Done")[0]) / 2;
  const tasks = ["Write the docs", "Fix the layout", "Ship it"];
  for (const name of tasks) {
    drag(ui, point(name), point("Plan the release"), { frames: 4 });
    ui.settle();
  }
  // Drop on the blank body below the heading of the now empty column.
  const [x, y] = point("To do");
  drag(ui, point("Plan the release"), [x, y + 70], { frames: 4 });
  ui.settle();
  expect(point("Plan the release")[0]).toBeLessThan(halfway);
  for (const name of tasks) expect(point(name)[0]).toBeGreaterThan(halfway);
});
