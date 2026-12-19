import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, clickAndAdvance } from "./fixtures";

test("rapid counter changes expose only the current number, including sign and digit count changes", () => {
  const ui = mountRetainedPreview("numeric-text");
  const value = () => ui.controls("label").map(c => c.label).filter(label => /^-?\d+$/.test(label ?? ""));
  for (let i = 1; i <= 10; i++) {
    clickAndAdvance(ui, button("Increase"), 15_000_000);
    expect(value()).toEqual([String(i)]);
  }
  for (let i = 9; i >= -1; i--) {
    ui.click(button("Decrease"));
    expect(value()).toEqual([String(i)]);
  }
  ui.advance(2_000_000_000);
  expect(value()).toEqual(["-1"]);
});
