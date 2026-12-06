import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

test("scrolling reports entry, half and full coverage on both viewport edges", () => {
  const ui = mountRetainedPreview("scroll--visibility");
  const {left, top} = ui.control(target("group", "Scroll viewport")).bounds;
  const labels = ["Within 32 px", "In view", "Half visible", "Fully visible"];
  const check = (scroll: number, active: number) => {
    ui.scroll(left + 30, top + 60, 0, scroll);
    ui.advance(0);
    labels.forEach((label, index) => expect(ui.hasText(label + (index < active ? " · yes" : " · no"))).toBe(true));
  };
  check(0, 1);
  check(24, 1);
  check(1, 2);
  check(39, 3);
  check(40, 4);
  check(80, 3);
  check(39, 2);
  check(1, 1);
  check(-120, 4);
});

test("Tab, Shift-Tab and accessibility focus reveal the whole focus ring", () => {
  const ui = mountRetainedPreview("scroll--focus-ring");
  const viewport = ui.control(target("group", "Commands")).bounds;
  for (let i = 0; i < 5; i++) ui.key("Tab");
  const rename = ui.control(target("button", "Rename"));
  expect(rename.focused).toBe(true);
  expect(viewport.bottom - rename.bounds.bottom).toBeCloseTo(5, 0);

  for (let i = 0; i < 3; i++) ui.key("Tab", ["shift"]);
  const open = ui.control(target("button", "Open"));
  expect(open.focused).toBe(true);
  expect(open.bounds.top - viewport.top).toBeCloseTo(5, 0);

  ui.focus(target("button", "Close"));
  const close = ui.control(target("button", "Close"));
  expect(close.focused).toBe(true);
  expect(viewport.bottom - close.bounds.bottom).toBeCloseTo(5, 0);
});
