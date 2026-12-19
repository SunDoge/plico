import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pressKeys, target } from "./fixtures";

const mac = process.platform === "darwin";
const grouped = () => mountRetainedPreview("data-table--sectioned");
const run = (i: number) => target("row", `Run ${i}`);

test.skipIf(mac)("page selection uses the clipped viewport and measured row heights, skipping headers", () => {
  const ui = grouped();
  const bounds = ui.control(target("table", "Build history")).bounds!;
  const short = ui.control(run(3)).bounds!;
  const tall = ui.control(run(4)).bounds!;
  expect(tall.bottom - tall.top).toBeGreaterThan(short.bottom - short.top);
  expect(tall.top).toBeLessThan(bounds.bottom);
  expect(tall.bottom).toBeGreaterThan(bounds.bottom);

  ui.click(run(1));
  ui.key("PageDown");
  expect(ui.control(run(4)).selected).toBe(true);
  ui.key("PageDown", ["shift"]);
  const chosen = () => ui.controls("row").filter(x => x.selected).map(x => x.label);
  expect(chosen()).toEqual(["Run 4", "Run 5", "Run 7"]);
  ui.key("PageUp", ["control"]);
  expect(chosen()).toEqual(["Run 4", "Run 5", "Run 7"]);
  ui.key("Space", ["control"]);
  expect(chosen()).toEqual(["Run 5", "Run 7"]);
  pressKeys(ui, "Home", "PageUp");
  expect(chosen()).toEqual(["Run 1"]);
  pressKeys(ui, "End", "PageDown");
  expect(chosen()).toEqual(["Run 25"]);
});

for (const slug of ["outline", "outline-table"]) {
  test.skipIf(mac)(`${slug} pages across its visible hierarchy and retracts Shift selection`, () => {
    const ui = mountRetainedPreview(slug);
    const row = (label: string) => target("treeitem", label);
    ui.click(row("lib.rs"));
    ui.key("PageDown", ["shift"]);
    const chosen = () => ui.controls("treeitem").filter(x => x.selected).map(x => x.label);
    expect(chosen()).toEqual(["lib.rs", "widgets.rs", "README.md"]);
    ui.key("PageUp", ["shift"]);
    expect(chosen()).toEqual(["src", "lib.rs"]);
    ui.key("PageUp");
    expect(chosen()).toEqual(["src"]);
  });
}

test.skipIf(!mac)("macOS PageDown scrolls the body while the row selection stays put", () => {
  const ui = grouped();
  ui.click(run(2));
  const before = ui.control(run(5)).bounds!.top;
  ui.key("PageDown");
  expect(ui.control(run(5)).bounds!.top).toBeLessThan(before);
  ui.key("PageUp");
  expect(ui.control(run(2)).selected).toBe(true);
  expect(ui.control(run(5)).bounds!.top).toBeCloseTo(before, 0);
});
