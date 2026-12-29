// Run after building the browser_probe example with wasm-bindgen --target web.
// args: wasm-bindgen output directory, optional browser name or Chrome executable.
// The local fixture contains red/green/blue half-second VP9 shots and a 440 Hz Opus tone.
const assert = require("node:assert/strict");
const http = require("node:http");
const fs = require("node:fs/promises");
const path = require("node:path");
const { chromium, firefox, webkit } = require("playwright");

async function smoke(directory, selection = "chromium") {
  const pkg = path.resolve(directory);
  const serve = async (req, res) => {
    try {
      const url = new URL(req.url, "http://localhost");
      const name = url.pathname;
      if (name === "/rgb.webm" && url.searchParams.has("cors")) {
        res.setHeader("Access-Control-Allow-Origin", "*");
      }
      if (name === "/") {
        res.writeHead(200, { "Content-Type": "text/html" });
        return res.end("<button>Play</button>");
      }
      const file = name === "/rgb.webm" ? path.join(__dirname, "rgb.webm") : path.resolve(pkg, "." + name);
      if (name !== "/rgb.webm" && !file.startsWith(pkg + path.sep)) throw Error("outside package");
      const data = await fs.readFile(file);
      const type = file.endsWith(".js") ? "text/javascript" : file.endsWith(".wasm") ? "application/wasm" : "video/webm";
      if (name === "/rgb.webm") {
        res.setHeader("Accept-Ranges", "bytes");
        const range = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range || "");
        if (range) {
          const start = Number(range[1]);
          const end = range[2] ? Math.min(Number(range[2]), data.length - 1) : data.length - 1;
          if (start > end) {
            res.writeHead(416, { "Content-Range": `bytes */${data.length}` });
            return res.end();
          }
          res.writeHead(206, { "Content-Type": type, "Content-Length": end - start + 1,
            "Content-Range": `bytes ${start}-${end}/${data.length}` });
          return res.end(data.subarray(start, end + 1));
        }
      }
      res.writeHead(200, { "Content-Type": type, "Content-Length": data.length });
      res.end(data);
    } catch {
      res.writeHead(404);
      res.end();
    }
  };
  const server = http.createServer(serve);
  const origin = http.createServer(serve);
  await Promise.all([server, origin].map(s => new Promise(resolve => s.listen(0, "127.0.0.1", resolve))));
  let browser, sink;
  try {
    const engines = { chromium, firefox, webkit };
    const engine = engines[selection] || chromium;
    if (selection === "webkit" && process.platform === "linux") sink = require("./webkit-audio.cjs").openAudioSink();
    browser = await engine.launch({
      executablePath: engines[selection] ? undefined : selection,
      headless: true,
      // The Linux WebKit VA VP9 decoder intermittently supplies empty YUV
      // frames on paused seeks. Use libvpx for this deterministic RGB fixture.
      ...(sink ? {
        env: { ...process.env, PULSE_SINK: sink.name, GST_PLUGIN_FEATURE_RANK: [process.env.GST_PLUGIN_FEATURE_RANK, "vp9dec:MAX"].filter(Boolean).join(",") },
      } : {}),
    });
    const page = await browser.newPage();
    const errors = [];
    page.on("pageerror", e => errors.push(String(e)));
    await page.goto("http://127.0.0.1:" + server.address().port);
    await page.evaluate(async () => {
      // Capture the real element only to inspect its decoded audio. The
      // readiness, controls, and RGBA pixels are read via the Rust player.
      const create = document.createElement.bind(document);
      document.createElement = (...args) => {
        const el = create(...args);
        if (args[0] === "video") window.media = el;
        return el;
      };
      const { default: init, Probe } = await import("/browser_probe.js");
      await init();
      window.Probe = Probe;
      window.bytes = new Uint8Array(await (await fetch("/rgb.webm")).arrayBuffer());
      window.player = new Probe(bytes);
      window.blobUrl = media.src;
      window.channels = (color, channel) => color !== undefined &&
        (color >> (16 - channel * 8) & 255) > 200 && [0,1,2].every(i => i === channel || (color >> (16-i*8) & 255) < 45);
    });
    async function expectPausedPicture(probe, channel) {
      const result = await page.waitForFunction(probe => {
        const value = window[probe].color();
        if (value === undefined || media.seeking || !media.paused) return undefined;
        const canvas = document.createElement("canvas");
        canvas.width = media.videoWidth;
        canvas.height = media.videoHeight;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        ctx.drawImage(media, 0, 0);
        const { data } = ctx.getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1);
        return { bitmap: [value >> 16 & 255, value >> 8 & 255, value & 255], native: Array.from(data), time: media.currentTime };
      }, probe);
      const { bitmap, native, time } = await result.jsonValue();
      await result.dispose();
      assert.equal(native[3], 255, `transparent video frame at ${time}s`);
      for (let i = 0; i < 3; i++) {
        assert.ok(i === channel ? native[i] > 200 : native[i] < 45, `unexpected native RGB ${native} at ${time}s`);
        assert.ok(Math.abs(bitmap[i] - native[i]) <= 2, `bitmap RGB ${bitmap} differs from native ${native} at ${time}s`);
      }
    }
    await assert.rejects(page.evaluate(() => new Probe(new Uint8Array())), /no data/);
    assert.equal(await page.evaluate(async () => (await (await fetch(blobUrl)).blob()).type), "video/webm");
    await page.waitForFunction(() => player.state() === "Ready");
    await expectPausedPicture("player", 0);
    assert.ok(await page.evaluate(() => player.duration() > 1.45 && player.duration() < 1.65));
    assert.equal(await page.evaluate(() => player.color()), undefined);
    await page.evaluate(() => player.seek(0.75));
    await expectPausedPicture("player", 1);
    await page.evaluate(() => player.seek(1.25));
    await expectPausedPicture("player", 2);
    await page.evaluate(useAnalyser => {
      player.seek(0);
      document.querySelector("button").onclick = () => {
        if (useAnalyser) {
          window.audio = new AudioContext();
          window.analyser = audio.createAnalyser();
          audio.createMediaElementSource(media).connect(analyser).connect(audio.destination);
          audio.resume();
        }
        player.play();
      };
    }, !sink);
    await page.click("button");
    await page.waitForFunction(() => player.playing() && !player.muted());
    if (sink) await sink.expectTone();
    else await page.waitForFunction(() => {
      const samples = new Float32Array(analyser.fftSize);
      analyser.getFloatTimeDomainData(samples);
      return player.playing() && !player.muted() && samples.some(v => Math.abs(v) > 0.02);
    });
    await page.evaluate(() => {
      player.looping(true);
      player.rate(1.5);
      player.volume(0.4);
      player.presentation(false, true);
    });
    assert.deepEqual(await page.evaluate(() => [player.playing(), player.speed()]), [true, 1.5]);
    const gain = await page.evaluate(() => player.gain());
    assert.ok(Math.abs(gain - 0.4) < 0.0001, `unexpected device volume ${gain}`);
    await page.evaluate(() => player.mute(true));
    assert.equal(await page.evaluate(() => player.playing()), false);
    await page.evaluate(() => player.presentation(true, false));
    await page.waitForFunction(() => player.playing());
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.waitForFunction(() => !player.playing());
    await page.evaluate(() => player.pause());
    await page.emulateMedia({ reducedMotion: "no-preference" });
    assert.equal(await page.evaluate(() => player.playing()), false);
    await page.evaluate(() => {
      player.looping(false);
      // An app may replay immediately when it first sees Ended, before the
      // element's own queued ended listener has updated cached play intent.
      media.addEventListener("ended", () => {
        window.replay = { start: player.state(), events: [], advanced: false, picture: false };
        const controller = new AbortController();
        const observe = event => {
          if (event !== "frame" && replay.events.length < 40) {
            replay.events.push([event, player.state(), player.position(), media.paused, media.seeking, media.readyState]);
          }
          if (!player.playing() || player.position() <= 0.65) return;
          replay.advanced = true;
          const rgb = player.color();
          replay.picture ||= channels(rgb, 1) || channels(rgb, 2);
          if (replay.picture) controller.abort();
        };
        for (const event of ["play", "playing", "pause", "seeking", "seeked", "timeupdate", "ended", "error"]) {
          media.addEventListener(event, () => observe(event), { signal: controller.signal });
        }
        const frame = () => {
          observe("frame");
          if (!replay.picture && !media.ended) requestAnimationFrame(frame);
        };
        player.seek(0.6);
        player.play();
        replay.from = player.position();
        requestAnimationFrame(frame);
      }, { once: true, capture: true });
      player.seek(player.duration() - 0.1);
      player.play();
    });
    try {
      await page.waitForFunction(() => window.replay?.advanced && replay.picture, null, { timeout: 8000 });
    } catch (error) {
      const info = await page.evaluate(() => ({ replay: window.replay, state: player.state(),
        position: player.position(), paused: media.paused, ended: media.ended, seeking: media.seeking,
        readyState: media.readyState, mediaError: media.error?.message, hidden: document.hidden }));
      throw new Error("Replay did not advance with decoded pixels: " + JSON.stringify(info), { cause: error });
    }
    const replay = await page.evaluate(() => ({ start: replay.start, from: replay.from }));
    assert.equal(replay.start, "Ended");
    assert.ok(Math.abs(replay.from - 0.6) < 0.03, `replay started at ${replay.from}s`);
    await page.evaluate(() => { player.pause(); player.seek(player.duration() - 0.15); player.looping(true); player.play(); });
    await page.waitForFunction(() => player.playing() && player.position() < 0.2);
    await page.evaluate(() => player.close());
    assert.equal(await page.evaluate(() => player.state()), "Closed");
    assert.equal(await page.evaluate(() => media.isConnected), false);
    assert.equal(await page.evaluate(() => fetch(blobUrl).then(() => true, () => false)), false);
    const last = await page.evaluate(() => player.wakes());
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.equal(await page.evaluate(() => player.wakes()), last);
    await page.evaluate(() => { player.free(); window.bad = new Probe(new Uint8Array([1,2,3])); });
    await page.waitForFunction(() => bad.state() === "Failed");
    await page.evaluate(() => bad.free());
    await page.evaluate(() => {
      window.externalBlob = URL.createObjectURL(new Blob([bytes], {type: "video/webm"}));
      window.external = Probe.from_url(externalBlob);
    });
    await expectPausedPicture("external", 0);
    assert.equal(await page.evaluate(async () => {
      external.free();
      const available = (await fetch(externalBlob)).ok;
      URL.revokeObjectURL(externalBlob);
      return available;
    }), true);
    const remote = `http://127.0.0.1:${origin.address().port}/rgb.webm`;
    await page.evaluate(url => { window.stream = Probe.from_url(url + "?cors"); }, remote);
    await expectPausedPicture("stream", 0);
    await page.evaluate(() => stream.seek(1.25));
    await expectPausedPicture("stream", 2);
    await page.evaluate(url => { stream.free(); window.denied = Probe.from_url(url); }, remote);
    await page.waitForFunction(() => denied.state() === "Failed");
    await page.evaluate(() => denied.free());
    // Exercise the display-refresh fallback and the muted retry after a denied
    // unmuted play request. Only the policy rejection is injected; playback,
    // video decoding and RGBA readback still use the browser media engine.
    await page.evaluate(() => {
      HTMLVideoElement.prototype.requestVideoFrameCallback = undefined;
      const play = HTMLMediaElement.prototype.play;
      HTMLMediaElement.prototype.play = function () {
        if (!this.muted) return Promise.reject(new DOMException("user gesture required", "NotAllowedError"));
        return play.call(this);
      };
      window.fallback = new Probe(bytes);
      fallback.play();
    });
    await page.waitForFunction(() => fallback.playing() && fallback.muted() && channels(fallback.color(), 1));
    await page.evaluate(() => fallback.free());
    assert.deepEqual(errors, []);
    console.log("Browser media: decoded RGB frames, audio samples, seek, playback preferences and teardown verified.");
  } finally {
    try { await browser?.close(); }
    finally {
      server.close();
      origin.close();
      await sink?.close();
    }
  }
}
module.exports = smoke;
if (require.main === module) {
  smoke(process.argv[2], process.argv[3]).catch(error => { console.error(error); process.exitCode = 1; });
}
