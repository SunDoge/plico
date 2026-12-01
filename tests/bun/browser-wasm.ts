import { join } from "node:path";
import { commandTimeout, runCommand } from "./process";

export async function buildBrowserWasm(
  cargoArgs: string[], artifact: string, outputName: string,
): Promise<string> {
  const target = process.env.CARGO_TARGET_DIR || "target";
  const output = join(target, outputName);
  const lock = Bun.TOML.parse(await Bun.file("Cargo.lock").text()) as {
    package: { name: string; version: string }[];
  };
  const version = lock.package.find(pkg => pkg.name === "wasm-bindgen")?.version;
  if (!version) throw new Error("Cargo.lock has no wasm-bindgen version");
  await runCommand([
    "cargo", "build", "--locked", "--profile", "ci", "--target", "wasm32-unknown-unknown", ...cargoArgs,
  ], commandTimeout);
  await runCommand([
    "mise", "exec", `github:wasm-bindgen/wasm-bindgen@${version}`, "--",
    "wasm-bindgen", "--target", "web", "--remove-name-section", "--out-dir", output,
    join(target, "wasm32-unknown-unknown", "ci", artifact),
  ], 120_000);
  return output;
}

export function chromePath() {
  return process.env.CHROMIUM_PATH || Bun.which("google-chrome");
}
