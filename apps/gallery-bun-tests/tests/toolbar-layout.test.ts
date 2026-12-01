import { expect, test } from "bun:test";
import {
  mountToolbarCommands,
  mountToolbarSpacer,
  type Session,
} from "../generated";
import { target } from "./fixtures";

const button = (label: string) => target("button", label);
const menu = (label: string) => target("menuitem", label);
const checkbox = (label: string) => target("menuitemcheckbox", label);
const pinned = checkbox("Keep pinned");
const more = button("More");
const openMore = (ui: Session) => {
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
  expect(() => ui.control(pinned)).toThrow("found 0 matches");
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
  expect(bounds.right - bounds.left).toBeGreaterThan(0);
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
    const leading = ui.placedTextBounds("Leading");
    const trailing = ui.placedTextBounds("Trailing");
    expect(trailing.left).toBeGreaterThan(leading.right + 100);
    return { left: leading.left, right: width - trailing.right };
  };
  const narrow = readEdges(400);
  const wide = readEdges(700);
  expect(Math.abs(narrow.left - wide.left)).toBeLessThan(1);
  expect(Math.abs(narrow.right - wide.right)).toBeLessThan(1);
});
