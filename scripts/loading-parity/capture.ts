import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { mountRetainedPreview } from "../../apps/gallery-bun-tests/generated";

const dir = process.argv[2];
if (!dir) throw new Error("Pass the output directory");
mkdirSync(dir, { recursive: true });
const ui = mountRetainedPreview("loading-indicators");
ui.resize(1000, 720);
ui.click({ role: "switch", label: "One-second cycles" });
const controls = ui.controls("progressbar");
if (controls.length !== 29) throw new Error("Expected all 29 progress indicators");
writeFileSync(join(dir, "bounds.json"), JSON.stringify(controls.map(({ label, bounds }) => ({ label, bounds }))));
for (let i = 0; i < 2; i++) {
  ui.screenshot({ scale: Number(process.argv[3] ?? 1), pngPath: join(dir, `gallery-${i}.png`) });
  ui.advance(300_000_000);
}
