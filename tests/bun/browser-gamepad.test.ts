import { expect, test } from "bun:test";
import { join } from "node:path";
import { chromium } from "playwright";
import { buildBrowserWasm, chromePath } from "./browser-wasm";
import { commandTimeout } from "./process";

test("browser controllers preserve analog values, connection order and disconnected handles", async () => {
  const output = await buildBrowserWasm(
    ["-p", "plico-gamepad", "--example", "gamepad_probe"],
    "examples/gamepad_probe.wasm", "browser-gamepad-probe",
  );
  const browser = await chromium.launch({ executablePath: chromePath() ?? undefined });
  try {
    const page = await browser.newPage();
    await page.route("http://localhost/**", async route => {
      const name = new URL(route.request().url()).pathname.slice(1);
      if (name === "") return route.fulfill({ contentType: "text/html", body: "<!doctype html>" });
      if (name !== "gamepad_probe.js" && name !== "gamepad_probe_bg.wasm") return route.abort();
      await route.fulfill({ path: join(output, name), contentType: name.endsWith(".wasm") ? "application/wasm" : "text/javascript" });
    });
    await page.goto("http://localhost/");
    const result = await page.evaluate(async () => {
      const url = "/gamepad_probe.js";
      const { default: init, Probe } = await import(url);
      await init();
      const original = navigator.getGamepads();
      const make = (index: number, id: string) => ({
        index, id, connected: true, buttons: Array.from({ length: 22 }, (_, i) => ({ value: i === 7 ? 0.375 : 0, pressed: i === 0 })),
        axes: [0.0625, -0.75, 0, 0, 0.5],
      });
      let devices: (ReturnType<typeof make> | null)[] = [null, make(1, "First")];
      Object.defineProperty(navigator, "getGamepads", { configurable: true, value: () => devices });
      const reader = new Probe();
      const count = reader.poll();
      reader.remember(0);
      const pressed = [...reader.snapshot()];
      devices[0] = make(0, "Second");
      reader.poll();
      reader.remember(0);
      const oldest = reader.name();
      // Reconnection with the same slot and name before the next poll.
      const unplug = Object.assign(new Event("gamepaddisconnected"), { gamepad: devices[1] });
      window.dispatchEvent(unplug);
      devices[1] = make(1, "First");
      const reconnectedCount = reader.poll();
      const stale = [reader.connected(), ...reader.snapshot()];
      reader.remember(0);
      const next = reader.name();
      devices = [];
      const remaining = reader.poll();
      reader.free();
      return { native: Array.isArray(original), count, pressed, oldest, next, reconnectedCount, stale, remaining };
    });
    expect(result).toEqual({ native: true, count: 1, pressed: [1, 0.375, 0.0625, -0.75], oldest: "First",
      next: "Second", reconnectedCount: 2, stale: [false, 0, 0, 0, 0], remaining: 0 });
  } finally { await browser.close(); }
}, commandTimeout + 180_000);
