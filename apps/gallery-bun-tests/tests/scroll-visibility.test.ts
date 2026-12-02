import { expect, test } from "bun:test";
import { mountPreview } from "../generated";
import { target } from "./fixtures";

test("scrolling reports entry, half and full coverage on both viewport edges", () => {
  const ui = mountPreview("scroll--visibility");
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
