import { test } from "bun:test";
import { buildBrowserWasm, chromePath } from "./browser-wasm";
import { commandTimeout, runCommand } from "./process";

test("browser media decodes video frames and plays audio in Chromium", async () => {
  const output = await buildBrowserWasm(
    ["-p", "plico-video", "--example", "browser_probe"],
    "examples/browser_probe.wasm", "browser-video-probe",
  );
  const chrome = chromePath();
  await runCommand([
    "node", "crates/plico-video/web/smoke.cjs", output, ...(chrome ? [chrome] : []),
  ], 120_000);
}, commandTimeout + 245_000);
