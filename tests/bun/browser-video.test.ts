import { test } from "bun:test";
import { bindings, chromePath } from "./browser-wasm";

test("browser media decodes video frames and plays audio in Chromium", async () => {
  await require("../../crates/plico-video/web/smoke.cjs")(bindings("browser-video-probe"), chromePath());
}, 120_000);
