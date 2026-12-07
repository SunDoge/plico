import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";

test("a held physical movement key advances in fixed steps, a tap fires once", () => {
  const ui = mountRetainedPreview("game-view");
  expect(ui.hasText("Position +0 · Shots 0")).toBe(true);
  ui.keyDown("d");
  ui.advance(50_000_000);
  expect(ui.hasText("Position +9 · Shots 0")).toBe(true);
  ui.keyUp("d");
  ui.keyDown(" ");
  ui.keyUp(" ");
  ui.advance(50_000_000);
  expect(ui.hasText("Position +9 · Shots 1")).toBe(true);
});

test("physical positions precede the layout and losing window focus releases held keys", () => {
  const ui = mountRetainedPreview("game-view");
  ui.keyDown("q", [], false, "KeyD");
  ui.advance(50_000_000);
  expect(ui.hasText("Position +9 · Shots 0")).toBe(true);
  ui.setWindowFocus(false);
  ui.setWindowFocus(true);
  ui.advance(50_000_000);
  expect(ui.hasText("Position +9 · Shots 0")).toBe(true);
  ui.keyDown("d", ["control"]);
  ui.advance(50_000_000);
  expect(ui.hasText("Position +9 · Shots 0")).toBe(true);
});

test("a pointer press is routed to the visible surface and an outside release ends capture", () => {
  const ui = mountRetainedPreview("game-view");
  const { left, top } = ui.control({ role: "group", label: "Flight deck" }).bounds;
  ui.pressAt(left+20, top+30);
  ui.releaseAt(left-2, top-2);
  ui.advance(20_000_000);
  expect(ui.hasText("Position +0 · Shots 1")).toBe(true);
  ui.clickAt(left-2, top-2);
  ui.advance(20_000_000);
  expect(ui.hasText("Position +0 · Shots 1")).toBe(true);
  ui.clickAt(left+20, top+30);
  ui.advance(20_000_000);
  expect(ui.hasText("Position +0 · Shots 2")).toBe(true);
});
