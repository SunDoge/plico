import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

const mac = process.platform === "darwin";
const families = [
  { slug: "outline", role: "treeitem", rows: ["src", "lib.rs", "widgets.rs", "README.md"] },
  { slug: "outline-table", role: "treeitem", rows: ["src", "lib.rs", "widgets.rs", "README.md"] },
  { slug: "data-table", role: "row", rows: ["Build 1", "Build 2", "Build 3", "Build 4"] },
] as const;

for (const { slug, role, rows } of families) {
  function fixture() {
    const ui = mountRetainedPreview(slug);
    return {
      ui,
      row: (i: number) => target(role, rows[i]!),
      selected: () => rows.filter((label) => ui.control(target(role, label)).selected === true),
    };
  }

  test(`${slug}: primary+Shift-click adds the range while preserving a separate row`, () => {
    const { ui, row, selected } = fixture();
    ui.click(row(0));
    ui.click(row(3), ["primary"]);
    expect(selected()).toEqual([rows[0], rows[3]]);
    ui.click(row(2), ["primary", "shift"]);
    expect(selected()).toEqual([rows[0], rows[2], rows[3]]);
    ui.click(row(3), ["shift"]);
    expect(selected()).toEqual(mac ? [rows[0], rows[3]] : [rows[3]]);
  });

  test(`${slug}: Shift+Home and Shift+Down extend and retract around the same row`, () => {
    const { ui, row, selected } = fixture();
    ui.click(row(2));
    ui.key("Home", ["shift"]);
    expect(selected()).toEqual([rows[0], rows[1], rows[2]]);
    ui.key("ArrowDown", ["shift"]);
    expect(selected()).toEqual([rows[1], rows[2]]);
  });

  if (!mac) {
    test(`${slug}: Ctrl+navigation moves the cursor alone and Ctrl+Space toggles its row`, () => {
      const { ui, row, selected } = fixture();
      ui.click(row(0));
      ui.key("ArrowDown", ["control"]);
      expect(selected()).toEqual([rows[0]]);
      ui.key("Space", ["control"]);
      expect(selected()).toEqual([rows[0], rows[1]]);
      ui.key("Space", ["control"]);
      expect(selected()).toEqual([rows[0]]);
      ui.key("ArrowDown", ["shift"]);
      expect(selected()).toEqual([rows[1], rows[2]]);
    });
  }
}
