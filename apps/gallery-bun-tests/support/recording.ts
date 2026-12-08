import { mkdir, mkdtemp, rename, rm } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import type { TreeSession, Target } from "../generated";
import { recordFrames, type Recording } from "../../../tools/recipes/src/recording";

export async function recordMp4<Result>(
  ui: Pick<TreeSession, "advance" | "motionTarget" | "targetMotionPending" | "screenshot">,
  options: { output: string; fps?: number; scale?: number },
  script: (recorder: Recording<Target>) => Result | Promise<Result>,
): Promise<Result> {
  const output = resolve(options.output);
  const fps = options.fps ?? 60;
  await mkdir(dirname(output), { recursive: true });
  const temporary = await mkdtemp(join(dirname(output), ".plico-record-"));
  const file = join(temporary, basename(output));
  let encoder: ReturnType<typeof startEncoder> | undefined;
  let size: [number, number] | undefined;

  try {
    const result = await recordFrames(ui, fps, async () => {
      const frame = ui.screenshot({ scale: options.scale });
      if (!encoder) {
        size = [frame.width, frame.height];
        encoder = startEncoder(frame.width, frame.height, fps, file);
      }
      if (size?.[0] !== frame.width || size[1] !== frame.height) {
        throw new Error("recording dimensions changed");
      }
      encoder.stdin.write(frame.rgba);
      await encoder.stdin.flush();
    }, script);
    if (!encoder) throw new Error("no recorded frames");
    await encoder.stdin.end();
    if (await encoder.exited !== 0) throw new Error("FFmpeg failed to encode the recording");
    await rename(file, output);
    return result;
  } finally {
    if (encoder) {
      if (encoder.exitCode === null) encoder.kill();
      await encoder.exited.catch(() => {});
    }
    await rm(temporary, { recursive: true, force: true });
  }
}

function startEncoder(width: number, height: number, fps: number, file: string) {
  return Bun.spawn([
    "ffmpeg", "-hide_banner", "-loglevel", "error", "-y",
    "-f", "rawvideo", "-pixel_format", "rgba", "-video_size", `${width}x${height}`,
    "-framerate", String(fps), "-i", "pipe:0",
    "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2",
    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-movflags", "+faststart",
    "-f", "mp4", file,
  ], { stdin: "pipe", stdout: "ignore", stderr: "inherit" });
}
