import { join } from "node:path";
import { test } from "bun:test";
import { commandTimeout, runCommand } from "./process";

test("browser media decodes video frames and plays audio in Chromium", async () => {
  const target = process.env.CARGO_TARGET_DIR || "target";
  const output = join(target, "browser-video-probe");
  const lock = Bun.TOML.parse(await Bun.file("Cargo.lock").text()) as {
    package: { name: string; version: string }[];
  };
  const version = lock.package.find(pkg => pkg.name === "wasm-bindgen")?.version;
  if (!version) throw new Error("Cargo.lock has no wasm-bindgen version");
  await runCommand([
    "cargo", "build", "--locked", "--profile", "ci", "-p", "plico-video",
    "--example", "browser_probe", "--target", "wasm32-unknown-unknown",
  ], commandTimeout);
  await runCommand([
    "mise", "exec", `github:wasm-bindgen/wasm-bindgen@${version}`, "--",
    "wasm-bindgen", "--target", "web", "--out-dir", output,
    join(target, "wasm32-unknown-unknown", "ci", "examples", "browser_probe.wasm"),
  ], 120_000);
  const chrome = process.env.CHROMIUM_PATH || Bun.which("google-chrome");
  await runCommand([
    "node", "crates/plico-video/web/smoke.cjs", output, ...(chrome ? [chrome] : []),
  ], 120_000);
}, commandTimeout + 245_000);
