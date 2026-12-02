import type { Bounds, ControlState } from "../generated";

export type MeasuredBox = Bounds | Pick<ControlState, "bounds">;

function boundsOf(box: MeasuredBox): Bounds {
  return "bounds" in box ? box.bounds : box;
}

export function widthOf(box: MeasuredBox): number {
  const { left, right } = boundsOf(box);
  return right - left;
}

export function heightOf(box: MeasuredBox): number {
  const { top, bottom } = boundsOf(box);
  return bottom - top;
}

/** Window coordinates in logical pixels, retaining fractional positions. */
export function centerOf(box: MeasuredBox): [number, number] {
  const { left, right, top, bottom } = boundsOf(box);
  return [(left + right) / 2, (top + bottom) / 2];
}
