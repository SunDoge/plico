import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

test("the Gallery lens follows the cursor across pages without an idle animation", () => {
  const ui = mountRetainedGallery();
  ui.scroll(114, 480, 0, 600);
  ui.click(target("treeitem", "Black hole"));
  ui.click(target("switch", "Gravitational lens"));
  ui.settle();

  const left = [790, 160] as const;
  const right = [870, 160] as const;
  const dark = (pixel: Uint8Array) => pixel.slice(0, 3).every(value => value < 25);
  ui.movePointer(...left);
  const first = ui.screenshot();
  expect(dark(pixels(first, ...left, 1))).toBe(true);
  expect(dark(pixels(first, ...right, 1))).toBe(false);
  expect(ui.framePending()).toBe(false);

  ui.movePointer(...right);
  const second = ui.screenshot();
  expect(dark(pixels(second, ...left, 1))).toBe(false);
  expect(dark(pixels(second, ...right, 1))).toBe(true);
  expect(ui.framePending()).toBe(false);
  ui.advance(500_000_000);
  expect(ui.screenshot().rgba).toEqual(second.rgba);

  ui.semanticClick(target("treeitem", "Workspace"));
  ui.movePointer(...right);
  expect(dark(pixels(ui.screenshot(), ...right, 1))).toBe(true);
}, 15_000);
