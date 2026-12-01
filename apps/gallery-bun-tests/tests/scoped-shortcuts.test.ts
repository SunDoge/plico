import { expect, test } from "bun:test";
import { mountScopedShortcuts } from "../generated";
import { target } from "./fixtures";

test("scoped shortcuts ignore repeats and fall back when a nested binding unmounts", () => {
  const ui = mountScopedShortcuts();
  ui.click(target("button", "Inside"));
  ui.key("F8");
  expect(ui.shortcutActivations()).toEqual(["nested"]);
  ui.keyDown("F8", [], true);
  ui.removeNestedShortcut();
  ui.key("F8");
  expect(ui.shortcutActivations()).toEqual(["nested", "root"]);
});
