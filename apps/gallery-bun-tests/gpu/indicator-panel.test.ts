import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

test("disk and battery paint opposite inclusive warning and critical thresholds", () => {
  const ui = mountRetainedPreview("meter--indicators");
  ui.resize(460, 360);
  const ink = (label: string) => {
    const b = ui.control(target("meter", label)).bounds;
    return Array.from(pixels(ui.screenshot(), Math.ceil(b.left + 5), Math.floor((b.top + b.bottom) / 2), 1));
  };
  const normal = [22, 163, 74, 255], warning = [217, 119, 6, 255], critical = [220, 38, 38, 255];
  expect(ink("Disk")).toEqual(warning);
  ui.focus(target("spinbutton", "Battery"));
  for (const [charge, color] of [[35, normal], [30, normal], [25, normal], [20, warning], [15, warning], [10, critical], [5, critical]] as const) {
    expect(ui.control(target("meter", "Battery")).numericValue).toBe(charge);
    expect(ink("Battery")).toEqual(color);
    ui.key("ArrowDown");
  }
  expect(ink("Battery")).toEqual([225, 225, 230, 255]);
});
