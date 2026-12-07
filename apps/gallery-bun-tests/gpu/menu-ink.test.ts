import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { button, target } from "../tests/fixtures";

test("menu text and template icons use resting, highlighted and disabled ink", () => {
  const ui = mountRetainedPreview("menu--command-icons");
  ui.resize(640, 540);
  const open = () => { ui.click(button("Actions")); ui.settle(); };
  const countInk = (label: string, rgb: number, icon = false) => {
    const bounds = ui.placedTextBounds(label);
    const left = Math.floor(bounds.left);
    const top = Math.floor(bounds.top);
    const patch = pixels(ui.screenshot(), icon ? left - 24 : left, top,
      icon ? 16 : Math.ceil(bounds.right) - left, Math.ceil(bounds.bottom) - top);
    const channels = [rgb >> 16, (rgb >> 8) & 255, rgb & 255];
    let count = 0;
    for (let i = 0; i < patch.length; i += 4) {
      if (channels.every((value, c) => Math.abs(value - patch[i + c]) <= 3)) count++;
    }
    return count;
  };
  open();
  ui.hover("Duplicate");
  ui.settle();
  expect(countInk("Save", 0x1d4ed8, true)).toBeGreaterThan(2);
  expect(countInk("Delete", 0xdc2626)).toBeGreaterThan(2);
  expect(countInk("Delete", 0xdc2626, true)).toBeGreaterThan(2);
  ui.hover("Save");
  ui.settle();
  expect(countInk("Save", 0xffffff, true)).toBeGreaterThan(2);
  expect(countInk("Save", 0x1d4ed8, true)).toBe(0);
  ui.hover("Delete");
  ui.settle();
  expect(countInk("Delete", 0xffffff)).toBeGreaterThan(2);
  expect(countInk("Delete", 0xdc2626)).toBe(0);
  ui.click(target("menuitemcheckbox", "Pinned"));
  open();
  expect(ui.control(target("menuitem", "Delete")).disabled).toBe(true);
  expect(countInk("Delete", 0x686870)).toBeGreaterThan(2);
  expect(countInk("Delete", 0x686870, true)).toBeGreaterThan(2);
}, 15_000);
