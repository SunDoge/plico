import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { keyTo } from "../support/interaction";
import { button, keyAndSettle, target } from "./fixtures";

test("accordion navigation skips open panels while Tab reaches their controls", () => {
  const ui = mountRetainedPreview("accordion--preferences");
  ui.resize(560, 480);
  const general = button("General"), privacy = button("Privacy"), keyboard = button("Keyboard");
  const share = target("checkbox", "Share usage data");
  ui.focus(general);
  keyTo(ui, "ArrowDown", privacy);
  keyAndSettle(ui, "Enter");
  expect(ui.control(general).expanded).toBe(true);
  expect(ui.control(privacy).expanded).toBe(true);
  keyTo(ui, "Tab", share);
  ui.key("Space");
  ui.focus(privacy);
  keyTo(ui, "End", keyboard);
  keyTo(ui, "ArrowDown", keyboard);
  keyTo(ui, "Home", general);
  keyTo(ui, "ArrowUp", general);
  keyTo(ui, "ArrowDown", privacy);
  ui.key("Space");
  expect(ui.visible(share)).toBe(false);
  keyAndSettle(ui, "Enter");
  expect(ui.control(share).checked).toBe("on");
});
