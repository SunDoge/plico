import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { centerOf } from "../support/geometry";
import { target } from "./fixtures";

test.each([320, 640])("indicator controls update independently at %ipx", width => {
  const ui = mountRetainedPreview("meter--indicators");
  ui.resize(width, 380);
  const battery = target("meter", "Battery");
  const rating = target("slider", "Rating");
  expect(ui.visible(target("progressbar", "Syncing"))).toBe(true);
  const disk = ui.control(target("meter", "Disk"));
  expect(disk).toMatchObject({numericValue: 412, maxNumericValue: 500});
  expect(disk.bounds.left).toBeGreaterThanOrEqual(0);
  expect(disk.bounds.right).toBeLessThanOrEqual(width);
  const meterBounds = ui.control(battery).bounds;
  const stepper = target("spinbutton", "Battery");
  const stepperBounds = ui.control(stepper).bounds;
  expect(meterBounds.right).toBeLessThan(stepperBounds.left);
  expect(stepperBounds.right).toBeLessThanOrEqual(width);
  ui.focus(stepper);
  for (const [key, value] of [["ArrowDown", 30], ["Home", 0], ["End", 100]] as const) {
    ui.key(key);
    expect(ui.control(battery).numericValue).toBe(value);
    expect(ui.hasText(`Battery: ${value}%`)).toBe(true);
  }
  ui.focus(rating);
  expect(ui.control(rating).numericValue).toBe(4);
  ui.key("ArrowRight");
  expect(ui.control(rating).numericValue).toBe(5);
  expect(ui.control(battery).numericValue).toBe(100);
  for (const name of ["Ada Lovelace", "Grace Hopper", "Alan Turing", "Margaret Hamilton"]) {
    ui.movePointer(...centerOf(ui.control(target("img", name))));
    ui.advance(600_000_000);
    expect(ui.visible(target("tooltip", name))).toBe(true);
  }
});
