import type { TreeSession } from "../generated";

export interface FrameSample<T> {
  readonly frame: number;
  readonly elapsedNs: number;
  readonly value: T;
}

export class FrameCheckError extends Error {
  constructor(
    readonly contract: string,
    readonly frame: number,
    readonly elapsedNs: number,
    cause: unknown,
  ) {
    const detail = cause instanceof Error ? cause.message : String(cause);
    super(
      `${contract} failed at frame ${frame} (+${elapsedNs} ns)\n${detail}`,
      { cause },
    );
    this.name = "FrameCheckError";
  }
}

/** Sample the current frame and check each consecutive pair at a fixed virtual interval. */
export function checkFrames<T>(
  session: Pick<TreeSession, "advance">,
  options: { contract: string; frames: number; frameNs: number },
  sample: () => T,
  check: (previous: FrameSample<T>, current: FrameSample<T>) => void,
): FrameSample<T>[] {
  const { contract, frames, frameNs } = options;
  if (!Number.isSafeInteger(frames) || frames < 1) {
    throw new RangeError("frames must be a positive safe integer");
  }
  if (!Number.isSafeInteger(frameNs) || frameNs < 1) {
    throw new RangeError("frameNs must be a positive safe integer");
  }
  if (!Number.isSafeInteger(frames * frameNs)) {
    throw new RangeError("elapsed virtual time must fit a safe integer");
  }

  const trace: FrameSample<T>[] = [];
  for (let frame = 0; frame <= frames; frame++) {
    const elapsedNs = frame * frameNs;
    try {
      if (frame !== 0) session.advance(frameNs);
      const current = { frame, elapsedNs, value: sample() };
      const previous = trace.at(-1);
      if (previous) check(previous, current);
      trace.push(current);
    } catch (cause) {
      throw new FrameCheckError(contract, frame, elapsedNs, cause);
    }
  }
  return trace;
}

/** Observe both sides of an input change at the same virtual instant. */
export function checkHandoff<T>(sample: () => T, change: () => void, check: (before: T, after: T) => void) {
  const before = sample();
  change();
  check(before, sample());
}
