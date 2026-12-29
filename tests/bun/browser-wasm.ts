import { join } from "node:path";

export function bindings(outputName: string) {
  return join(process.env.CARGO_TARGET_DIR || "target", outputName);
}

export function chromePath() {
  return process.env.CHROMIUM_PATH || Bun.which("google-chrome") || undefined;
}
