import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { recordFrames } from "../../../tools/recipes/src/recording";

test("recording can wait for two live button transitions on the same clock", async () => {
  const ui = mountRetainedPreview("button--appearances");
  const standard = { role: "button", label: "Standard" };
  const primary = { role: "button", label: "Primary" };
  const a = ui.motionTarget(standard);
  const b = ui.motionTarget(primary);
  const frames: [boolean, boolean][] = [];
  await recordFrames(ui, 60, () => {
    frames.push([ui.targetMotionPending(a), ui.targetMotionPending(b)]);
  }, async (recorder) => {
    ui.hover("Standard");
    await recorder.hold(35);
    ui.hover("Primary");
    expect([ui.targetMotionPending(a), ui.targetMotionPending(b)]).toEqual([true, true]);
    await Promise.all([
      recorder.waitForMotion({ target: standard }),
      recorder.waitForMotion({ target: primary }),
    ]);
    expect(frames.at(-1)).toEqual([false, false]);
  });
  expect(frames).toContainEqual([true, false]);
  expect(frames).toContainEqual([true, true]);
});
