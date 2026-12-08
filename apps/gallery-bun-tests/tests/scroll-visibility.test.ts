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

test("the basic scroll preview moves its two axes independently", () => {
  const ui = mountRetainedPreview("scroll");
  const horizontal = ui.control(target("group", "Horizontal cards")).bounds;
  const vertical = ui.control(target("group", "Vertical items")).bounds;
  const card = () => ui.control(target("label", "Card 2")).bounds;
  const item = () => ui.control(target("label", "Vertical item 2")).bounds;
  const origin = card();
  const itemOrigin = item();
  const x = horizontal.left + 35;
  const y = horizontal.top + 12;

  ui.scroll(x, y, 0, 40);
  expect(card()).toEqual(origin);
  ui.scroll(x, y, 53, 0);
  expect(card().left).toBeCloseTo(origin.left - 53, 0);
  expect(card().top).toBe(origin.top);
  expect(item()).toEqual(itemOrigin);

  ui.scroll(vertical.left + 35, vertical.top + 24, 0, 40);
  expect(item().top).toBeCloseTo(itemOrigin.top - 40, 0);
  expect(card().left).toBeCloseTo(origin.left - 53, 0);
});

test("dragging the horizontal scrollbar scrolls the cards and clamps at both ends", () => {
  const ui = mountRetainedPreview("scroll");
  const viewport = ui.control(target("group", "Horizontal cards")).bounds;
  const card = () => ui.control(target("label", "Card 1")).bounds;
  const start = card().left;
  const x = viewport.left + 15;
  const y = viewport.bottom - 6;
  ui.movePointer(x, y);
  ui.pressAt(x, y);
  ui.movePointer(viewport.right + 80, y);
  const last = ui.control(target("label", "Card 8")).bounds;
  expect(last.right).toBeLessThanOrEqual(viewport.right);
  expect(card().left).toBeLessThan(start - 200);
  ui.movePointer(viewport.left - 80, y);
  ui.releaseAt(viewport.left - 80, y);
  expect(card().left).toBeCloseTo(start, 0);
});
