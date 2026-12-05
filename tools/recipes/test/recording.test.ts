import { expect, test } from "bun:test";
import { recordFrames } from "../src/recording.ts";

test("parallel waits share frames and resume after their terminal frame is written", async () => {
  let time = 0;
  const frames: number[] = [];
  const completed: number[] = [];
  const source = {
    advance: (ns: number) => { time += ns; },
    motionTarget: (target: string) => target,
    targetMotionPending: (target: string) => time < Number(target),
  };
  await recordFrames(source, 50, async ({ timestampNs }) => {
    expect(timestampNs).toBe(time);
    await Promise.resolve();
    frames.push(timestampNs);
  }, async (recording) => {
    await Promise.all([40_000_000, 80_000_000].map(async (end) => {
      await recording.waitForMotion({ target: String(end) });
      expect(frames.at(-1)).toBe(end);
      completed.push(time);
    }));
    expect(time).toBe(80_000_000);
    await recording.hold(20);
  });
  expect(frames).toEqual([0, 20_000_000, 40_000_000, 60_000_000, 80_000_000, 100_000_000]);
  expect(completed).toEqual([40_000_000, 80_000_000]);
});

test("an unrelated loop can be waited on separately with a virtual timeout", async () => {
  const frames: number[] = [];
  const source = {
    advance: (_ns: number) => {},
    motionTarget: (target: string) => target,
    targetMotionPending: (target: string) => target === "loop",
  };
  await expect(recordFrames(source, 50, ({ timestampNs }) => {
    frames.push(timestampNs);
  }, (recording) => Promise.all([
    recording.waitForMotion({ target: "still" }),
    recording.waitForMotion({ target: "loop", timeoutMs: 35 }),
  ]))).rejects.toThrow('motion did not settle in 35 ms for "loop"');
  expect(frames).toEqual([0, 20_000_000, 40_000_000]);
});
