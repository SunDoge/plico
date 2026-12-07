import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

test("period pills share one tab selection across keyboard and pointer", () => {
  const ui = mountRetainedPreview("tabs--period");
  const tab = (name: string) => target("tab", name);
  ui.focus(tab("Day"));
  ui.key("ArrowRight");
  expect(ui.control(tab("Week"))).toMatchObject({ focused: true, selected: true });
  ui.click(tab("Month"));
  expect(ui.control(tab("Month")).selected).toBe(true);
  expect(ui.control(tab("Week")).selected).toBe(false);
});

test("Starred supports pointer and keyboard activation on the same switch", () => {
  const ui = mountRetainedPreview("switch--starred");
  const pill = target("switch", "Starred");
  const id = ui.control(pill).id;
  expect(ui.control(pill).checked).toBe("off");
  ui.click(pill);
  expect(ui.control(pill)).toMatchObject({ id, checked: "on", focused: true });
  ui.key("Space");
  expect(ui.control(pill)).toMatchObject({ id, checked: "off", focused: true });
});

test("fruit select keeps a provisional choice until committed", () => {
  const ui = mountRetainedPreview("select--checkmarks");
  const trigger = target("combobox", "Fruit");
  const highlight = (name: string) => {
    expect(ui.control(trigger)).toMatchObject({
      focused: true, activeDescendant: ui.control(target("option", name)).id,
    });
  };
  ui.click(trigger);
  highlight("Apple");
  const panel = ui.control(target("listbox", "Fruit")).bounds;
  const opener = ui.control(trigger).bounds;
  expect(Math.min(Math.abs(panel.top - opener.bottom), Math.abs(opener.top - panel.bottom))).toBeCloseTo(4);
  ui.key("End");
  highlight("Durian");
  ui.key("Escape");
  ui.key("ArrowDown");
  highlight("Apple");
  ui.key("C", ["shift"]);
  highlight("Cherry");
  ui.key("a"); // No option starts with "ca"; a fresh search would choose Apple.
  highlight("Cherry");
  ui.key("Space");
  expect(ui.control(trigger).expanded).toBe(false);
  ui.key("ArrowUp");
  highlight("Cherry");
});

test("equal segments keep their width and keyboard focus at a narrow viewport", () => {
  const ui = mountRetainedPreview("segmented--equal-width");
  ui.resize(216, 160);
  const width = (name: string) => {
    const bounds = ui.control(target("radio", name)).bounds;
    return bounds.right - bounds.left;
  };
  expect(width("Day")).toBeGreaterThan(0);
  expect(Math.abs(width("Day") - width("Full work week"))).toBeLessThanOrEqual(1);
  expect(Math.abs(width("Month") - width("Full work week"))).toBeLessThanOrEqual(1);

  ui.click(target("radio", "Month"));
  ui.key("ArrowRight");
  expect(ui.control(target("radio", "Day"))).toMatchObject({ focused: true, selected: true });
  ui.key("End");
  expect(ui.control(target("radio", "Month"))).toMatchObject({ focused: true, selected: true });
});
