/** One virtual clock and frame sink, shared by concurrent recording waits. */
export interface RecordingSource<Target> {
  advance(nanoseconds: number): void;
  motionTarget(target: Target): string;
  targetMotionPending(id: string): boolean;
}

export interface RecordingFrame {
  index: number;
  timestampNs: number;
}

export interface Recording<Target> {
  waitForMotion(options: { target: Target; timeoutMs?: number }): Promise<void>;
  hold(milliseconds: number): Promise<void>;
}

interface Wait {
  ready(timestampNs: number): boolean;
  deadlineNs: number;
  timeout?: string;
  resolve(): void;
  reject(error: unknown): void;
}

export async function recordFrames<Target, Result>(
  source: RecordingSource<Target>,
  fps: number,
  writeFrame: (frame: RecordingFrame) => void | Promise<void>,
  script: (recording: Recording<Target>) => Result | Promise<Result>,
): Promise<Result> {
  if (!Number.isInteger(fps) || fps < 1 || fps > 240) {
    throw new RangeError("recording fps must be an integer from 1 to 240");
  }

  const waits = new Set<Wait>();
  let frame = { index: 0, timestampNs: 0 };
  let scheduled = false;
  let stopped = false;
  let pumping: Promise<void> | undefined;
  let failure: { error: unknown } | undefined;

  function rejectWaits(error: unknown) {
    for (const wait of waits) wait.reject(error);
    waits.clear();
  }

  async function pump() {
    const batch = [...waits];
    const index = frame.index + 1;
    const timestampNs = Math.floor((index * 1_000_000_000) / fps);
    try {
      source.advance(timestampNs - frame.timestampNs);
      frame = { index, timestampNs };
      await writeFrame(frame);
      if (stopped) return;
      for (const wait of batch) {
        if (wait.ready(timestampNs)) {
          waits.delete(wait);
          wait.resolve();
        } else if (timestampNs >= wait.deadlineNs) {
          waits.delete(wait);
          wait.reject(new Error(wait.timeout));
        }
      }
    } catch (error) {
      failure = { error };
      rejectWaits(error);
    }
  }

  function schedule() {
    if (scheduled || pumping || stopped || failure || waits.size === 0) return;
    scheduled = true;
    // Give every continuation released by this frame a chance to run before
    // the next clock tick, including continuations behind Promise.all().
    setImmediate(() => {
      scheduled = false;
      if (stopped || failure || waits.size === 0) return;
      pumping = pump().finally(() => {
        pumping = undefined;
        schedule();
      });
    });
  }

  function waitFor(
    milliseconds: number,
    ready: Wait["ready"],
    timeout?: string,
  ): Promise<void> {
    if (stopped) return Promise.reject(new Error("recording has ended"));
    if (failure) return Promise.reject(failure.error);
    const deadlineNs = frame.timestampNs + Math.round(milliseconds * 1_000_000);
    if (!Number.isFinite(milliseconds) || milliseconds < 0 || !Number.isSafeInteger(deadlineNs)) {
      return Promise.reject(new RangeError("invalid virtual duration"));
    }
    const result = new Promise<void>((resolve, reject) => {
      waits.add({ deadlineNs, ready, timeout, resolve, reject });
    });
    // The caller still receives rejection. This also handles waits abandoned
    // by a failing script without creating an unhandled rejection.
    void result.catch(() => {});
    schedule();
    return result;
  }

  const recording: Recording<Target> = {
    async waitForMotion({ target, timeoutMs = 5_000 }) {
      const id = source.motionTarget(target);
      return waitFor(
        timeoutMs,
        () => !source.targetMotionPending(id),
        `motion did not settle in ${timeoutMs} ms for ${JSON.stringify(target)}`,
      );
    },
    hold(milliseconds) {
      const start = frame.timestampNs;
      return waitFor(milliseconds, (now) => now - start >= Math.round(milliseconds * 1_000_000));
    },
  };

  await writeFrame(frame);
  try {
    const result = await script(recording);
    if (failure) throw failure.error;
    if (waits.size) throw new Error("recording ended with pending waits");
    return result;
  } finally {
    stopped = true;
    rejectWaits(new Error("recording has ended"));
    await pumping;
  }
}
