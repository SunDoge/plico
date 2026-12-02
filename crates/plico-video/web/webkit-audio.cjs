// Linux Playwright WebKit's MediaElementAudioSourceNode can stall ordinary
// video playback. Sample the browser's real output in a private virtual sink.
const { execFileSync, spawn } = require("node:child_process");
const { randomUUID } = require("node:crypto");
const { setTimeout: delay } = require("node:timers/promises");

exports.openAudioSink = function () {
  const name = "plico_video_" + randomUUID().replaceAll("-", "");
  const moduleId = execFileSync("pactl", [
    "load-module", "module-null-sink", "sink_name=" + name, "rate=48000", "channels=1",
  ], { encoding: "utf8" }).trim();
  const monitor = spawn("parec", [
    "--raw", "--device=" + name + ".monitor", "--channels=1", "--rate=8000",
    "--format=s16le", "--latency-msec=30",
  ], { stdio: ["ignore", "pipe", "inherit"] });
  let failure;
  const stopped = new Promise(resolve => {
    monitor.once("error", error => { failure = error; resolve(); });
    monitor.once("close", code => { failure ??= new Error("private audio monitor exited: " + code); resolve(); });
  });
  // The test fixture has a 440 Hz sine. Check contiguous 100 ms windows,
  // retaining only a partial window when a pipe read splits samples.
  let pending = Buffer.alloc(0);
  let tone = false;
  monitor.stdout.on("data", chunk => {
    if (tone) return;
    pending = Buffer.concat([pending, chunk]);
    while (pending.length >= 1600) {
      let peak = 0, crossings = 0, previous = 0;
      for (let offset = 0; offset < 1600; offset += 2) {
        const sample = pending.readInt16LE(offset);
        peak = Math.max(peak, Math.abs(sample));
        if (previous <= 0 && sample > 0) crossings++;
        previous = sample;
      }
      pending = pending.subarray(1600);
      if (peak > 500 && crossings >= 42 && crossings <= 46) {
        tone = true;
        return;
      }
    }
  });
  return {
    name,
    async expectTone() {
      const deadline = Date.now() + 5000;
      while (!tone) {
        if (failure) throw failure;
        if (Date.now() > deadline) throw new Error("no 440 Hz tone on the browser's private audio output");
        await delay(20);
      }
    },
    async close() {
      monitor.kill();
      await stopped;
      execFileSync("pactl", ["unload-module", moduleId]);
    },
  };
};
