import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { radio } from "./fixtures";

test("audio waveform summarizes the complete stereo signal at the selected resolution", () => {
  const ui = mountRetainedPreview("audio-waveform");
  for (const [label, count] of [["8 ms", 250], ["32 ms", 63], ["128 ms", 16], ["8 ms", 250]] as const) {
    ui.click(radio(label));
    expect(ui.hasText(`Stereo · 2 s · ${count} peak groups`)).toBe(true);
  }
});
