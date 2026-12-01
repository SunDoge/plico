import { expect } from "bun:test";
import { centerOf, type MeasuredBox } from "./geometry";
import type { Session, Target } from "../generated";

/** Assert against the current semantic tree, including the target in failures. */
export function expectFocus(ui: Session, target: Target) {
  expect(ui.control(target).focused, `focus on ${target.role} "${target.label}"`).toBe(true);
}

/** One ordinary keystroke followed by its expected focus destination. */
export function keyTo(ui: Session, key: string, target: Target) {
  ui.key(key);
  expectFocus(ui, target);
}

/** Press and release at the same measured point, without a preceding hover. */
export function tapCenter(ui: Session, box: MeasuredBox) {
  const point = centerOf(box);
  ui.pressAt(...point);
  ui.releaseAt(...point);
}
