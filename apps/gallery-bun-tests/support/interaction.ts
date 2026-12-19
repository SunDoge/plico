import { expect } from "bun:test";
import { centerOf, type MeasuredBox } from "./geometry";
import type { KeyModifier, TreeSession, Target } from "../generated";

/** Assert against the current semantic tree, including the target in failures. */
export function expectFocus(ui: Pick<TreeSession, "control">, target: Target) {
  expect(ui.control(target).focused, `focus on ${target.role} "${target.label}"`).toBe(true);
}

/** One keystroke followed by its expected focus destination. */
export function keyTo(
  ui: Pick<TreeSession, "key" | "control">,
  key: string,
  target: Target,
  modifiers?: KeyModifier[],
) {
  ui.key(key, modifiers);
  expectFocus(ui, target);
}

/** Press and release at the same measured point, without a preceding hover. */
export function tapCenter(ui: Pick<TreeSession, "pressAt" | "releaseAt">, box: MeasuredBox) {
  const point = centerOf(box);
  ui.pressAt(...point);
  ui.releaseAt(...point);
}

type Point = readonly [number, number];
type DragOptions = {
  frames?: number;
  frameNs?: number;
  holdNs?: number;
  beforeRelease?: () => void;
} & ({ input?: "pointer"; cancel?: never } | { input: "touch"; cancel?: boolean });

/** Move in equal steps. Advance before each move, then hold and inspect before lifting. */
export function drag(
  ui: Pick<TreeSession, "touchAt" | "pressAt" | "advance" | "movePointer" | "releaseAt">,
  from: Point,
  to: Point,
  options: DragOptions = {},
) {
  const { frames = 1, frameNs = 0, holdNs = 0, beforeRelease } = options;
  if (!Number.isSafeInteger(frames) || frames < 1) {
    throw new RangeError("frames must be a positive safe integer");
  }
  for (const ns of [frameNs, holdNs]) {
    if (!Number.isSafeInteger(ns) || ns < 0) {
      throw new RangeError("virtual intervals must be nonnegative safe integers");
    }
  }
  const touch = options.input === "touch";
  if (touch) ui.touchAt("down", ...from);
  else ui.pressAt(...from);
  for (let frame = 1; frame <= frames; frame++) {
    if (frameNs) ui.advance(frameNs);
    const t = frame / frames;
    const x = frame === frames ? to[0] : from[0] + (to[0] - from[0]) * t;
    const y = frame === frames ? to[1] : from[1] + (to[1] - from[1]) * t;
    if (touch) ui.touchAt("move", x, y);
    else ui.movePointer(x, y);
  }
  if (holdNs) ui.advance(holdNs);
  beforeRelease?.();
  if (touch) ui.touchAt(options.cancel ? "cancel" : "up", ...to);
  else ui.releaseAt(...to);
}
