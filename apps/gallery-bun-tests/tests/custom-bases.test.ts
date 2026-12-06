import { expect, test } from "bun:test";
import { mountPreview, mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

test("period pills share one tab selection across keyboard and pointer", () => {
  const ui = mountPreview("tabs--period");
  const tab = (name: string) => target("tab", name);
  ui.focus(tab("Day"));
  ui.key("ArrowRight");
  expect(ui.control(tab("Week"))).toMatchObject({ focused: true, selected: true });
  ui.click(tab("Month"));
  expect(ui.control(tab("Month")).selected).toBe(true);
  expect(ui.control(tab("Week")).selected).toBe(false);
});

test("Starred supports pointer and keyboard activation on the same switch", () => {
  const ui = mountPreview("switch--starred");
  const pill = target("switch", "Starred");
  expect(ui.control(pill).checked).toBe("off");
  ui.click(pill);
  expect(ui.control(pill).checked).toBe("on");
  ui.key("Space");
  expect(ui.control(pill).checked).toBe("off");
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
