import assert from "node:assert/strict";
import type { Page } from "playwright";
import type { Fixture } from "./native-text-fixtures";

export interface Geometry {
  width: number;
  height: number;
  baseline: number;
  lines: string[];
}

// Read the DOM's real alphabetic baseline from a zero-sized inline block.
// Fixed-baseline cases isolate rasterization. The other cases keep the CSS line box.
export async function render(page: Page, test: Fixture, scale: number): Promise<Geometry[]> {
  await page.setContent('<!doctype html><html lang="zh-CN"><body></body></html>');
  await page.addStyleTag({ content: [
    "body { margin: 0; overflow: hidden }",
    "div { position: absolute; white-space: pre; font-synthesis: none }",
    "i { display: inline-block; width: 0; height: 0; vertical-align: baseline }",
  ].join("\n") });
  assert.equal(await page.evaluate(() => devicePixelRatio), scale);
  return page.evaluate(async c => {
    document.body.style.background = c.background;
    const nodes = c.rows.map(row => {
      const div = document.createElement("div");
      const span = document.createElement("span");
      const marker = document.createElement("i");
      span.textContent = row.text;
      div.append(span);
      const alpha = (row.alpha ?? 255).toString(16).padStart(2, "0");
      Object.assign(div.style, {
        left: row.x + "px", top: (row.top ?? 0) + "px", fontFamily: c.fontFamily,
        fontSize: row.size + "px", fontWeight: row.weight, color: (row.color ?? c.foreground) + alpha,
        lineHeight: row.lineHeight ? row.lineHeight + "px" : "1",
        width: row.width ? row.width + "px" : "max-content",
      });
      if (row.ellipsis) Object.assign(div.style, { overflow: "hidden", textOverflow: "ellipsis" });
      else if (row.width) Object.assign(div.style, { whiteSpace: "pre-wrap", overflowWrap: "anywhere" });
      // A marker before an unbreakable URL would itself introduce a wrap opportunity.
      if (row.width && !row.ellipsis) {
        const probe = div.cloneNode(false) as HTMLElement;
        probe.style.visibility = "hidden";
        probe.append(marker);
        document.body.append(probe);
      } else {
        div.prepend(marker);
      }
      document.body.append(div);
      return { div, marker, span, row };
    });
    await document.fonts.ready;
    const offsets = nodes.map(n => n.row.baseline === undefined ? n.row.top : n.row.baseline - n.marker.getBoundingClientRect().top);
    nodes.forEach((n, i) => n.div.style.top = offsets[i] + "px");
    return nodes.map(({ div, marker, row, span }) => {
      const baseline = marker.getBoundingClientRect().top;
      const box = div.getBoundingClientRect();
      if (row.baseline !== undefined && Math.abs(baseline - row.baseline) > 0.02) throw Error("Baseline mismatch");
      if (box.right > c.width + 0.02 || box.top < 0 || box.bottom > c.height) throw Error("Clipped text: " + row.text);
      const lines: string[] = [];
      if (row.width && !row.ellipsis && row.lineHeight) {
        const range = document.createRange();
        let offset = 0;
        for (const ch of row.text) {
          range.setStart(span.firstChild!, offset);
          offset += ch.length;
          if (ch === "\n") continue;
          range.setEnd(span.firstChild!, offset);
          const r = range.getBoundingClientRect();
          const i = Math.floor((r.top + r.height / 2 - box.top) / row.lineHeight);
          lines[i] = (lines[i] ?? "") + ch;
        }
      }
      return { width: span.getBoundingClientRect().width, height: box.height, baseline, lines };
    });
  }, test);
}

// The CSS DevTools font inspection API is specific to Chromium.
export async function checkFaces(page: Page, test: Fixture, dom: Geometry[], resolved: Set<string>) {
  const session = await page.context().newCDPSession(page);
  await session.send("DOM.enable");
  await session.send("CSS.enable");
  const { root } = await session.send("DOM.getDocument");
  const { nodeIds } = await session.send("DOM.querySelectorAll", { nodeId: root.nodeId, selector: "span" });
  assert.equal(nodeIds.length, test.rows.length);
  const faces = new Map<number, Set<string>>();
  const seen = new Set<string>();
  for (const [i, nodeId] of nodeIds.entries()) {
    const { size, weight, text, width, ellipsis } = test.rows[i];
    // CSS can synthesize U+2026 in the primary Latin face for a CJK label.
    // An exact fit can have a fractional DOM width one layout unit beyond
    // the edge. Use the integer overflow check for these fixed-width cases.
    const truncated = ellipsis && width && Math.round(dom[i].width) > width;
    const key = [size, weight, text, truncated].join("/");
    if (seen.has(key)) continue;
    seen.add(key);
    const { fonts } = await session.send("CSS.getPlatformFontsForNode", { nodeId });
    const suffix: Record<number, string> = { 400: "Regular", 500: "Medium", 700: "Bold" };
    const families = [];
    if (truncated || /[a-z0-9 ]/i.test(text)) families.push("NotoSans");
    if (/\p{Script=Han}/u.test(text)) families.push("NotoSansCJKsc");
    const actual = fonts.map(f => f.postScriptName).sort();
    assert.deepEqual(actual.map(s => s.split("-")[0]), families, "Check Chromium fonts for " + text);
    for (const face of actual) {
      if (suffix[weight]) {
        assert.equal(face.split("-")[1], suffix[weight]);
        assert(resolved.has(face), "Check Fontconfig matches for " + face);
      }
      if (!faces.has(weight)) faces.set(weight, new Set());
      faces.get(weight)!.add(face);
    }
  }
  return Object.fromEntries([...faces].map(([weight, names]) => [weight, [...names]]));
}
