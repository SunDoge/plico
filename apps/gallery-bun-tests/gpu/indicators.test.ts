import { expect, test } from "bun:test";
import { pixels } from "../support/pixels";
import { mountRetainedPreview } from "../generated";
import { target } from "../tests/fixtures";

test("unknown-length progress enters from either end of the track, meets at mid-cycle and exits", () => {
  const ui = mountRetainedPreview("progress--activity");
  const targets = ["Receiving", "Sending"].map(label => ui.control(target("progressbar", label)));
  const row = (image: ReturnType<typeof ui.screenshot>, n: number) => {
    const { left, right, top, bottom } = targets[n]!.bounds;
    const y = Math.floor((top + bottom) / 2);
    return pixels(image, Math.round(left), y, Math.round(right - left));
  };
  const first = ui.screenshot();
  const spans = (n: number, image: ReturnType<typeof ui.screenshot>) => {
    const bg = row(first, n), current = row(image, n);
    const xs: number[] = [];
    for (let i = 0; i < bg.length; i += 4) {
      if (Math.max(...[0, 1, 2].map(k => Math.abs(bg[i+k]! - current[i+k]!))) > 30) xs.push(i / 4);
    }
    return xs;
  };
  const w = row(first, 0).length / 4;
  ui.advance(350_000_000);
  const quarter = ui.screenshot();
  for (const [n, start] of [[0, 0.025], [1, 0.675]] as const) {
    const xs = spans(n, quarter);
    expect(Math.abs(xs[0]! - w * start)).toBeLessThan(2);
    expect(Math.abs(xs.length - w * 0.3)).toBeLessThan(3);
  }
  ui.advance(350_000_000);
  const half = ui.screenshot();
  for (const n of [0, 1]) expect(Math.abs(spans(n, half)[0]! - w * 0.35)).toBeLessThan(2);
  ui.advance(700_000_000);
  const next = ui.screenshot();
  for (const n of [0, 1]) expect(row(next, n)).toEqual(row(first, n));
}, 15_000);

test("late-mounted spinners paint the same spoke and advance together", () => {
  const ui = mountRetainedPreview("progress--activity");
  ui.advance(310_000_000);
  ui.click(target("checkbox", "Show second spinner"));
  const crop = (frame: ReturnType<typeof ui.screenshot>, label: string) => {
    const box = ui.control(target("progressbar", label)).bounds;
    return pixels(frame, Math.round(box.left), Math.round(box.top),
      Math.round(box.right - box.left), Math.round(box.bottom) - Math.round(box.top));
  };
  const before = ui.screenshot();
  const first = crop(before, "Primary activity");
  expect(crop(before, "Secondary activity")).toEqual(first);
  ui.advance(75_000_000);
  const after = ui.screenshot();
  const primary = crop(after, "Primary activity");
  expect(primary).not.toEqual(first);
  expect(crop(after, "Secondary activity")).toEqual(primary);
}, 15_000);

test("meter changes fill color at each inclusive threshold and keeps the track geometry", () => {
  const ui = mountRetainedPreview("meter");
  const meter = target("meter", "Disk usage");
  const { left, right, bottom } = ui.control(meter).bounds;
  const sample = (value: number) => {
    ui.setNumericValue("Adjust usage", value);
    expect(ui.control(meter).numericValue).toBe(value);
    return pixels(ui.screenshot(), Math.floor(left + 12), Math.floor(bottom - 4), 1).subarray(0, 3);
  };
  const normal = sample(79);
  const warn = sample(80);
  expect(warn).not.toEqual(normal);
  expect(sample(94)).toEqual(warn);
  expect(sample(95)).not.toEqual(warn);
  expect(ui.control(meter).bounds.right).toBe(right);
  expect(sample(70)).toEqual(normal);
});
