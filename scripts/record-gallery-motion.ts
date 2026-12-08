import { mountRetainedPreview } from "../apps/gallery-bun-tests/generated";
import { recordMp4 } from "../apps/gallery-bun-tests/support/recording";

const output = process.argv[2];
if (!output) throw new Error("Usage: bun scripts/record-gallery-motion.ts <output.mp4>");

const ui = mountRetainedPreview("button--appearances");
ui.resize(560, 250);
await recordMp4(ui, { output, fps: 60 }, async (recorder) => {
  ui.hover("Standard");
  await recorder.hold(65);
  ui.hover("Primary");
  await Promise.all([
    recorder.waitForMotion({ target: { role: "button", label: "Standard" } }),
    recorder.waitForMotion({ target: { role: "button", label: "Primary" } }),
  ]);
  await recorder.hold(250);
});
