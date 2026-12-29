// Optional Linux diagnostic. Keep machine-specific captures out of CI goldens.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { chromium, firefox, webkit, type Browser } from "playwright";
import { chromePath } from "./browser-wasm";
import { checkFaces, render, type Geometry } from "./native-text-dom";
import { fixtures, type Fixture } from "./native-text-fixtures";
import { pixels } from "./native-text-pixels";

const output = "reports/native-text";
const engines = process.argv.includes("--all-browsers") ? [chromium, firefox, webkit] : [chromium];

const build = execFileSync("cargo", [
  "build", "--locked", "--profile", "ci", "-p", "plico-shell", "--example", "text_quality_probe",
  "--message-format=json-render-diagnostics",
], { maxBuffer: 16 << 20, encoding: "utf8" });
const probe = build.trim().split("\n").map(line => JSON.parse(line))
  .find(msg => msg.target?.name === "text_quality_probe" && msg.executable)?.executable;
assert.equal(typeof probe, "string");

function native(dir: string, test: Fixture) {
  mkdirSync(dir, { recursive: true });
  const manifest = join(dir, "case.json");
  writeFileSync(manifest, JSON.stringify(test, null, 2));
  const fontLog = execFileSync(probe, ["--native", "--cases", manifest, "--output", dir], {
    env: { ...process.env, FC_DEBUG: "1" }, maxBuffer: 16 << 20, encoding: "utf8",
  });
  writeFileSync(join(dir, "fontconfig.log"), fontLog);
  return new Set([...fontLog.matchAll(/postscriptname:\s+"([^"]+)"/g)].map(m => m[1]));
}

// Distinguish intrinsic widths from allocated/truncated boxes. Cross-engine
// differences are diagnostic. The host's own line-height contract is mandatory.
function geometry(test: Fixture, plico: Geometry[], dom: Geometry[]) {
  assert.equal(plico.length, test.rows.length);
  assert.equal(dom.length, test.rows.length);
  const maxWidthError: Record<string, number> = {};
  let maxBaselineError = 0, wrapped = 0, sameBreaks = 0, sameCount = 0;
  const breaks = (row: Geometry) => row.lines.map(s => s.trimEnd()).join("\n");
  test.rows.forEach(({ text, width, lineHeight, ellipsis }, i) => {
    const a = plico[i], b = dom[i];
    if (!width) {
      const group = !/\p{Script=Han}/u.test(text) ? "latin" : text.includes(" ") ? "mixed" : "cjk";
      maxWidthError[group] = Math.max(maxWidthError[group] ?? 0, Math.abs(a.width - b.width));
    }
    if (lineHeight) {
      for (const g of [a, b]) {
        const lines = width && !ellipsis ? g.lines.length : 1;
        assert(Math.abs(g.height - lines * lineHeight) < 0.02, "Inconsistent line boxes: " + text);
      }
    }
    if (width && !ellipsis) {
      wrapped++;
      if (breaks(a) === breaks(b)) sameBreaks++;
      if (a.lines.length === b.lines.length) sameCount++;
    } else {
      maxBaselineError = Math.max(maxBaselineError, Math.abs(a.baseline - b.baseline));
    }
  });
  return { maxWidthError, maxBaselineError, wrapped, sameBreaks, sameCount };
}

async function compare(browser: Browser, test: Fixture, resolved: Set<string>) {
  const engine = browser.browserType().name();
  const dir = join(output, test.name);
  const results = [];
  for (const scale of test.scales) {
    const page = await browser.newPage({
      locale: "zh-CN", viewport: { width: test.width, height: test.height }, deviceScaleFactor: scale,
    });
    try {
      const dom = await render(page, test, scale);
      const faces = engine === "chromium" ? await checkFaces(page, test, dom, resolved) : undefined;
      const prefix = join(dir, "plico-text-quality-" + scale + "x");
      const plico: Geometry[] = JSON.parse(readFileSync(prefix + ".json", "utf8"));
      const metrics = geometry(test, plico, dom);
      const path = join(dir, engine + "-" + scale + "x");
      writeFileSync(path + ".json", JSON.stringify(dom));
      const ink = [];
      if (!test.measureOnly) {
        const screenshot = await page.screenshot({ path: path + ".png", scale: "device" });
        const nativePng = readFileSync(prefix + ".png");
        for (const png of [nativePng, screenshot]) {
          assert.equal(png.readUInt32BE(16), test.width * scale);
          assert.equal(png.readUInt32BE(20), test.height * scale);
        }
        if (/^(tones|glyphs|lines)-/.test(test.name)) {
          const a = await pixels(page, nativePng, test, scale);
          const b = await pixels(page, screenshot, test, scale);
          for (const [i, sample] of a.entries()) {
            ink.push({ plico: sample, browser: b[i], ratio: sample.ink / b[i].ink,
              concentrationDelta: sample.concentration - b[i].concentration });
          }
        }
      }
      results.push({ scale, ...metrics, faces, ink });
    } finally {
      await page.close();
    }
  }
  const samples = results.flatMap(r => r.ink);
  const coverage = samples.length ? "ink ratio " + (samples.reduce((s, v) => s + v.ratio, 0) / samples.length).toFixed(4) : "";
  const count = results.reduce((s, r) => s + r.wrapped, 0);
  const wrapping = count ? "same wraps " + results.reduce((s, r) => s + r.sameBreaks, 0) + "/" + count : "";
  console.log(engine, test.name, coverage, wrapping);
  return { engine, version: browser.version(), results };
}

const tests = [...fixtures()].map(test => ({
  test, resolved: native(join(output, test.name), test), comparisons: [] as Awaited<ReturnType<typeof compare>>[],
}));
for (const engine of engines) {
  const executablePath = (engine === chromium && chromePath()) || engine.executablePath();
  const browser = await engine.launch({ executablePath });
  try {
    for (const { test, resolved, comparisons } of tests) {
      comparisons.push(await compare(browser, test, resolved));
      writeFileSync(join(output, test.name, "measurements.json"), JSON.stringify(comparisons, null, 2));
    }
  } finally {
    await browser.close();
  }
}
