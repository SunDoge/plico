import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, radio, target } from "./fixtures";

test("monthly sales retains the selected month through a shuffle", () => {
  const ui = mountRetainedPreview("chart-sales");
  const caption = () => ui.controls("label").find(c => c.label?.startsWith("Jan: $"))?.label;
  ui.click(button("Jan"));
  const original = caption();
  expect(original).toBeDefined();
  const bar = ui.control(button("Jan"));
  const february = ui.control(button("Feb")).bounds;
  expect(bar.bounds.right).toBeLessThan(february.left);
  expect(bar.bounds.bottom).toBe(february.bottom);
  ui.click(button("Shuffle"));
  expect(ui.control(button("Jan"))).toMatchObject({ id: bar.id, bounds: bar.bounds });
  ui.advance(100_000_000);
  expect(ui.control(button("Jan")).bounds.top).not.toBe(bar.bounds.top);
  expect(caption()).toBeDefined();
  expect(caption()).not.toBe(original);
  ui.click(button("Jan"));
  expect(ui.hasText("Click a bar to choose its month.")).toBe(true);
});

test("normalized weekly stacks use a percentage axis", () => {
  const ui = mountRetainedPreview("chart-stacked-area");
  ui.click(radio("Shares"));
  expect(ui.hasText("100%")).toBe(true);
  ui.click(radio("Values"));
  expect(ui.hasText("100%")).toBe(false);
  expect(ui.hasText("150")).toBe(true);
});

test("log and symlog controls reposition the same observations", () => {
  const latency = mountRetainedPreview("chart-latency");
  const read = () => latency.control(target("group", "Read latency")).bounds;
  const logarithmic = read();
  latency.click(target("checkbox", "Logarithmic scale"));
  expect(read().top).toBeGreaterThan(logarithmic.top);
  latency.click(target("checkbox", "Logarithmic scale"));
  expect(read()).toEqual(logarithmic);

  const signed = mountRetainedPreview("chart-symlog");
  const y = (n: string) => signed.control(target("group", "Change " + n)).bounds.top;
  const [positive, zero, negative] = ["+10", "+0", "-10"].map(y);
  signed.click(radio("c=100"));
  expect(y("+10")).toBeGreaterThan(positive);
  expect(y("-10")).toBeLessThan(negative);
  expect(y("+0")).toBe(zero);
});

test("donut hit testing distinguishes the first sector from the hole", () => {
  const ui = mountRetainedPreview("chart-donut");
  const { left, top } = ui.control(target("group", "Platform shares")).bounds;
  ui.movePointer(left + 162, top + 90);
  ui.settle();
  expect(ui.hasText("4.2M")).toBe(false);
  expect(ui.controls("label").filter(c => c.label === "46%")).toHaveLength(2);
  ui.movePointer(left + 90, top + 90);
  ui.settle();
  expect(ui.hasText("4.2M")).toBe(true);
});

test("scatter exposes the measurement for each of its 72 points", () => {
  const ui = mountRetainedPreview("chart-scatter");
  const measurements = ui.controls("tooltip").filter(c => c.label?.endsWith("L/100 km"));
  expect(measurements).toHaveLength(72);
});

test("live samples are selectable with the keyboard", () => {
  const ui = mountRetainedPreview("chart-live");
  ui.focus(target("group", "Live samples"));
  ui.key("ArrowRight");
  const caption = () => ui.controls("label").find(c => c.label?.includes(" s ago"))?.label;
  const first = caption();
  expect(first).toBeDefined();
  ui.key("ArrowRight");
  expect(caption()).toBeDefined();
  expect(caption()).not.toBe(first);

  const area = ui.control(target("group", "Live samples")).bounds;
  ui.movePointer(area.right - 3, (area.top + area.bottom) * 0.5);
  expect(caption()).toMatch(/^0 s ago · \d+%$/);
  ui.movePointer(area.right + 12, area.bottom + 6);
  expect(ui.hasText("Point at the line or use the arrow keys.")).toBe(true);
});
