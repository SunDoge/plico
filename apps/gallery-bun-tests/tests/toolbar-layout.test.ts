import { widthOf } from "../support/geometry";
import { expect, test } from "bun:test";
import {
  mountRetainedPreview,
  mountToolbarCommands,
  mountToolbarSpacer,
  type TreeSession,
} from "../generated";
import { button, target } from "./fixtures";

const menu = (label: string) => target("menuitem", label);
const checkbox = (label: string) => target("menuitemcheckbox", label);
const pinned = checkbox("Keep pinned");
const more = button("More");
const openMore = (ui: TreeSession) => {
  ui.click(more);
  ui.settle();
};

test("expanding with the overflow open reveals the original toolbar commands", () => {
  const ui = mountToolbarCommands(180, 210, false);
  ui.settle();
  openMore(ui);
  expect(ui.control(pinned).id).toBeDefined();
  ui.resize(620, 210);
  ui.settle();
  expect(ui.visible(pinned)).toBe(false);
  expect(ui.hasText("More")).toBe(false);
  ui.click(button("Keep pinned"));
  expect(ui.toolbarState().pinned).toBe(true);
});

test("wrapping keeps narrow toolbar controls out of an overflow menu", () => {
  const ui = mountToolbarCommands(180, 260, true);
  ui.settle();
  expect(ui.hasText("More")).toBe(false);
  expect(ui.hasText("Export format")).toBe(true);
  expect(ui.hasText("Keep pinned")).toBe(true);
});

test("toolbar forwards overflow actions and restores command identity after resize", () => {
  const ui = mountToolbarCommands(620, 210, false);
  const original = ui.control(button("Keep pinned"));
  expect(ui.hasText("More")).toBe(false);
  ui.click(button("Save"));
  ui.resize(180, 210);
  ui.settle();
  expect(ui.hasText("Save")).toBe(true);
  expect(ui.hasText("Keep pinned")).toBe(false);
  openMore(ui);
  const exportFormat = menu("Export format");
  expect(ui.control(pinned).checked).toBe("off");
  expect(ui.control(checkbox("Locked")).disabled).toBe(true);
  expect(ui.control(pinned).bounds.top).toBeLessThan(
    ui.control(exportFormat).bounds.top,
  );
  ui.click(pinned);
  expect(ui.toolbarState()).toMatchObject({ pinned: true, saved: 1 });
  openMore(ui);
  expect(ui.control(pinned).checked).toBe("on");
  ui.click(exportFormat);
  ui.settle();
  expect(ui.toolbarState().menuOpen).toBe(true);
  const pdf = menu("Export as PDF");
  const bounds = ui.control(pdf).bounds;
  expect(widthOf(bounds)).toBeGreaterThan(0);
  ui.click(pdf);
  expect(ui.toolbarState()).toMatchObject({ exported: 1, menuOpen: false });
  openMore(ui);
  ui.click(menu("Duplicate"));
  expect(ui.toolbarState().duplicated).toBe(1);
  ui.resize(620, 210);
  ui.settle();
  expect(ui.control(button("Keep pinned"))).toMatchObject({
    id: original.id,
    pressed: "on",
  });
  expect(ui.hasText("More")).toBe(false);
});

test("toolbar spacer absorbs width and keeps its edge spacing", () => {
  const ui = mountToolbarSpacer();
  const readEdges = (width: number) => {
    ui.resize(width, 200);
    const leading = ui.control(button("Leading")).bounds;
    const trailing = ui.control(button("Trailing")).bounds;
    expect(trailing.left).toBeGreaterThan(leading.right + 100);
    return { left: leading.left, right: width - trailing.right };
  };
  const narrow = readEdges(400);
  const wide = readEdges(700);
  expect(Math.abs(narrow.left - wide.left)).toBeLessThan(1);
  expect(Math.abs(narrow.right - wide.right)).toBeLessThan(1);
});

test("document toolbar preserves style and view choices through overflow", () => {
  const ui = mountRetainedPreview("toolbar--document");
  ui.resize(820, 320);
  ui.settle();
  ui.click(button("New"));
  expect(ui.hasText("New document")).toBe(true);
  ui.click(button("More options"));
  ui.settle();
  ui.click(menu("New Report"));
  expect(ui.hasText("New Report")).toBe(true);
  ui.click(button("Bold"));
  ui.click(target("radio", "Grid"));
  ui.resize(190, 320);
  ui.settle();
  openMore(ui);
  expect(ui.control(checkbox("Bold")).checked).toBe("on");
  expect(ui.control(checkbox("Grid")).checked).toBe("on");
  ui.key("End");
  ui.key("ArrowUp");
  ui.settle();
  ui.click(checkbox("Columns"));
  openMore(ui);
  ui.key("End");
  ui.settle();
  ui.click(checkbox("Inspector"));
  ui.resize(820, 320);
  ui.settle();
  expect(ui.control(target("radio", "Columns"))).toMatchObject({ checked: "on", selected: true });
  expect(ui.control(target("radio", "Grid"))).toMatchObject({ checked: "off", selected: false });
  expect(ui.control(button("Inspector")).pressed).toBe("on");
  expect(ui.control(button("Bold")).pressed).toBe("on");
});

test("split menu searches multiword commands and uses idle Space to activate", () => {
  const ui = mountRetainedPreview("toolbar--document");
  ui.resize(820, 380);
  ui.click(button("More options"));
  ui.settle();
  for (const key of ["N", "E", "W"]) ui.key(key, ["shift"]);
  ui.key("Space");
  ui.key("r");
  expect(ui.control(menu("New Report")).focused).toBe(true);
  ui.key("é");
  expect(ui.control(menu("New Résumé")).focused).toBe(true);
  ui.advance(1_000_000_000);
  ui.key("Space");
  expect(ui.hasText("New Résumé")).toBe(true);
  expect(ui.control(button("More options")).expanded).toBe(false);
});

test("toolbar overflow cycles repeated initials and preserves command modifiers", () => {
  const ui = mountRetainedPreview("toolbar--document");
  ui.resize(190, 360);
  ui.settle();
  openMore(ui);
  ui.key("I", ["shift"]);
  expect(ui.control(checkbox("Italic")).focused).toBe(true);
  ui.key("I", ["shift"]);
  expect(ui.control(checkbox("Inspector")).focused).toBe(true);
  ui.key("b", ["control"]);
  expect(ui.control(checkbox("Inspector")).focused).toBe(true);
  ui.advance(1_000_000_000);
  ui.key("B", ["shift"]);
  expect(ui.control(checkbox("Bold")).focused).toBe(true);
});


test("toolbar uses one tab stop and remembers the focused command", () => {
  const ui = mountToolbarCommands(620, 210, false);
  ui.key("Tab");
  expect(ui.control(button("Save")).focused).toBe(true);
  ui.key("ArrowRight");
  expect(ui.control(button("Keep pinned")).focused).toBe(true);
  ui.key("End");
  expect(ui.control(button("Duplicate")).focused).toBe(true);
  ui.key("Tab");
  expect(ui.control(button("Outside")).focused).toBe(true);
  ui.key("Tab", ["shift"]);
  expect(ui.control(button("Duplicate")).focused).toBe(true);
});

test("arrow navigation crosses both segments of a split button in the toolbar", () => {
  const ui = mountRetainedPreview("toolbar--document");
  ui.resize(820, 320);
  ui.key("Tab");
  for (const label of ["New", "More options", "Open"]) {
    expect(ui.control(button(label)).focused).toBe(true);
    if (label !== "Open") ui.key("ArrowRight");
  }
});
