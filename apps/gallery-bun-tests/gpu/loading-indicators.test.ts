import { expect, test } from "bun:test";
import { mountRetainedPreview, type Bounds, type Screenshot } from "../generated";
import { centerOf, heightOf, widthOf } from "../support/geometry";
import { pixels } from "../support/pixels";
import { target } from "../tests/fixtures";

function family() {
  const ui = mountRetainedPreview("loading-indicators");
  ui.resize(1000, 720);
  ui.click(target("switch", "One-second cycles"));
  return ui;
}

function crop(frame: Screenshot, bounds: Bounds) {
  const x = Math.ceil(bounds.left), y = Math.ceil(bounds.top);
  return pixels(frame, x, y, Math.floor(bounds.right) - x, Math.floor(bounds.bottom) - y);
}

// Compare the composited RGB to the local background. This works with either
// theme without requiring the renderer to return a separate alpha channel.
function sampler(frame: Screenshot, box: Bounds) {
  const [cx, cy] = centerOf(box);
  const scale = heightOf(box);
  const bg = pixels(frame, Math.floor(box.left + 1), Math.floor(box.top + 1), 1);
  return (degrees: number, radius: number) => {
    const angle = degrees * Math.PI / 180;
    const x = Math.floor(cx + Math.sin(angle) * radius * scale);
    const y = Math.floor(cy - Math.cos(angle) * radius * scale);
    const rgb = pixels(frame, x, y, 1);
    return Math.max(...[0, 1, 2].map(i => Math.abs(rgb[i]! - bg[i]!)));
  };
}

test("Comet and Orbit fade clockwise towards the head and rotate a quarter turn", () => {
  const ui = family();
  for (const turn of [0, 90]) {
    if (turn) ui.advance(250_000_000);
    const frame = ui.screenshot();
    // Capture lays out text with the renderer’s font metrics. Read the
    // bounds from that frame before advancing the headless session again.
    const c = sampler(frame, ui.control(target("progressbar", "Comet")).bounds);
    const o = sampler(frame, ui.control(target("progressbar", "Orbit")).bounds);
    // At the conic seam a single device pixel can straddle the tail and
    // head. Probe inside the cap on the transparent side of the gradient.
    // Without the opaque dot the entire sampled patch is near background.
    const cometHead = Math.max(...[3, 5].flatMap(angle =>
      [0.42, 0.44, 0.46].map(radius => c(turn + angle, radius))));
    expect(cometHead).toBeGreaterThan(90);
    expect(c(0, 0)).toBeLessThan(5);
    const ramp = [35, 110, 200, 295].map(angle => c(turn + angle, 0.44));
    for (let i = 1; i < ramp.length; i++) expect(ramp[i]! - ramp[i - 1]!).toBeGreaterThan(8);
    expect(cometHead - ramp[3]!).toBeGreaterThan(4);

    // Orbit's right half is empty at rest. Its left half fades up from
    // the bottom, while the opaque centre dot stays fixed throughout.
    const center = o(0, 0);
    expect(center).toBeGreaterThan(90);
    expect(o(turn + 90, 0.39)).toBeLessThan(5);
    const arc = [215, 270, 325].map(angle => o(turn + angle, 0.39));
    expect(arc[1]! - arc[0]!).toBeGreaterThan(10);
    expect(arc[2]! - arc[1]!).toBeGreaterThan(10);
    expect(arc[2]!).toBeGreaterThan(center * 0.60);
  }
}, 15_000);

test("every loading indicator paints, moves, and repeats after two cycles", () => {
  const ui = family();
  const first = ui.screenshot();
  const all = ui.controls("progressbar");
  expect(all).toHaveLength(29);
  ui.advance(300_000_000);
  const animated = ui.screenshot();
  ui.advance(2_000_000_000);
  const repeated = ui.screenshot();
  for (const { label, bounds } of all) {
    expect(heightOf(bounds), label).toBeCloseTo(40);
    const width = label === "Bouncing dots" ? 46 : label === "Linear dots" ? 37.5 : 40;
    // Accessibility bounds are pixel snapped, including the half-pixel dot row.
    expect(Math.abs(widthOf(bounds) - width), label).toBeLessThanOrEqual(0.5);
    const before = crop(first, bounds);
    const after = crop(animated, bounds);
    let changed = 0;
    for (let i = 0; i < after.length; i += 4) {
      if ([0, 1, 2].some(k => Math.abs(after[i + k]! - before[i + k]!) > 12)) changed++;
    }
    expect(changed, label).toBeGreaterThan(4);
    expect(crop(repeated, bounds), label).toEqual(after);
  }
  ui.click(target("switch", "Pause animations"));
  ui.advance(700_000_000);
  const paused = ui.screenshot();
  for (const { label, bounds } of all) {
    expect(crop(paused, bounds), label).toEqual(crop(repeated, bounds));
  }
}, 15_000);

test("reduced motion keeps the dot row, nine blocks and five wave bars visible and still", () => {
  const ui = family();
  ui.setReducedMotion(true);
  const first = ui.screenshot();
  ui.advance(625_000_000);
  const later = ui.screenshot();
  for (const label of ["Bouncing dots", "Blocks", "Wave"]) {
    const bounds = ui.control(target("progressbar", label)).bounds;
    expect(crop(later, bounds), label).toEqual(crop(first, bounds));
    const width = widthOf(bounds), height = heightOf(bounds);
    const at = (x: number, y: number) =>
      pixels(first, Math.floor(bounds.left + x), Math.floor(bounds.top + y), 1);
    const bg = at(1, 1);
    const ink = (x: number, y: number) =>
      [0, 1, 2].some(k => Math.abs(at(x, y)[k]! - bg[k]!) > 80);

    if (label === "Bouncing dots") {
      for (const x of [5, 23, 41]) expect(ink(x, height / 2)).toBe(true);
      for (const x of [13, 32]) expect(ink(x, height / 2)).toBe(false);
      expect(ink(width / 2, height / 2 - 8)).toBe(false);
    } else if (label === "Blocks") {
      for (const y of [5, 20, 35]) for (const x of [5, 20, 35]) expect(ink(x, y)).toBe(true);
      for (const gap of [12, 28]) {
        expect(ink(gap, height / 2)).toBe(false);
        expect(ink(width / 2, gap)).toBe(false);
      }
    } else {
      // At rest MyGO's Wave grows from 0.4 to 1.0 of the box height.
      const lengths = [2, 11, 20, 29, 38].map(x =>
        Array.from({ length: 40 }, (_, y) => Number(ink(x, y))).reduce((a, b) => a + b, 0));
      for (const [i, n] of lengths.entries()) expect(Math.abs(n - (16 + i * 6))).toBeLessThanOrEqual(2);
    }
  }
}, 15_000);
