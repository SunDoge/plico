import { expect, test } from "bun:test";
import { checkFrames, FrameCheckError } from "../support/frames";

test("frame contract samples the starting frame and advances by the requested interval", () => {
  let time = 50;
  const session = {
    advance: (ns: number) => {
      time += ns;
    },
  };
  const trace = checkFrames(
    session,
    { contract: "clock sampling", frames: 3, frameNs: 7 },
    () => time,
    (before, after) => expect(after.value - before.value).toBe(7),
  );
  expect(trace).toEqual([
    { frame: 0, elapsedNs: 0, value: 50 },
    { frame: 1, elapsedNs: 7, value: 57 },
    { frame: 2, elapsedNs: 14, value: 64 },
    { frame: 3, elapsedNs: 21, value: 71 },
  ]);
});

test("frame contract preserves the assertion and stops on the failing frame", () => {
  let time = 0;
  const session = {
    advance: (ns: number) => {
      time += ns;
    },
  };
  const assertion = new Error("unexpected jump");
  try {
    checkFrames(
      session,
      { contract: "scroll return", frames: 5, frameNs: 10 },
      () => time,
      (_, current) => {
        if (current.frame === 2) throw assertion;
      },
    );
    throw new Error("expected frame contract to fail");
  } catch (error) {
    expect(error).toBeInstanceOf(FrameCheckError);
    expect(error).toMatchObject({
      frame: 2,
      elapsedNs: 20,
      cause: assertion,
      message: "scroll return failed at frame 2 (+20 ns)\nunexpected jump",
    });
  }
  expect(time).toBe(20);
});

test("frame contract rejects an interval outside the JS integer precision range", () => {
  const session = {
    advance: () => {
      throw new Error("clock should not advance");
    },
  };
  expect(() =>
    checkFrames(
      session,
      { contract: "invalid interval", frames: 1, frameNs: Number.MAX_SAFE_INTEGER + 1 },
      () => 0,
      () => {},
    ),
  ).toThrow(RangeError);
});
