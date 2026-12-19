import { heightOf, widthOf } from "../support/geometry";
import { expect, test } from "bun:test";
import {
  mountAttachment,
  mountRetainedPreview,
  type AttachmentConfig,
} from "../generated";
import { clickAndSettle, target } from "./fixtures";

const trigger = target("button", "Open");
const panel = target("dialog", "Attached panel");
const apply = target("button", "Apply");

const defaults: AttachmentConfig = {
  width: 420,
  height: 320,
  x: 150,
  y: 120,
  edge: 12,
  side: false,
  rtl: false,
  scale: 1,
  attachedOrigin: false,
};

function open(overrides: Partial<AttachmentConfig> = {}) {
  const ui = mountAttachment({ ...defaults, ...overrides });
  ui.click(trigger);
  return ui;
}

for (const [name, overrides, side] of [
  ["preferred below", {}, "below"],
  ["flip above", { y: 265 }, "above"],
  ["preferred inline end", { side: true }, "right"],
  ["flip away from right edge", { side: true, x: 320 }, "left"],
  ["RTL inline end", { side: true, rtl: true }, "left"],
  ["RTL flips at the left edge", { side: true, rtl: true, x: 22 }, "right"],
] as const) {
  test(`popover attachment ${name}`, () => {
    const ui = open(overrides);
    const anchor = ui.control(trigger).bounds;
    const popup = ui.control(panel).bounds;
    if (side === "below") expect(popup.top).toBeCloseTo(anchor.bottom + 6);
    if (side === "above") expect(popup.bottom).toBeCloseTo(anchor.top - 6);
    if (side === "right") expect(popup.left).toBeCloseTo(anchor.right + 6);
    if (side === "left") expect(popup.right).toBeCloseTo(anchor.left - 6);
    expect(popup.left).toBeGreaterThanOrEqual(defaults.edge - 0.01);
    expect(popup.top).toBeGreaterThanOrEqual(defaults.edge - 0.01);
    expect(popup.right).toBeLessThanOrEqual(
      defaults.width - defaults.edge + 0.01,
    );
    expect(popup.bottom).toBeLessThanOrEqual(
      defaults.height - defaults.edge + 0.01,
    );
  });
}

test("side attachment shrinks to fit and regains width when the viewport grows", () => {
  const ui = open({ side: true, width: 170, x: 105 });
  const first = ui.control(panel).bounds;
  expect(first.left).toBeCloseTo(12);
  expect(first.right).toBeCloseTo(99);
  ui.resize(420, 320);
  const grown = ui.control(panel).bounds;
  expect(grown.left).toBeCloseTo(171);
  expect(widthOf(grown)).toBeCloseTo(120);
});

test("narrow side attachment remeasures wrapped text before clamping its bottom", () => {
  const ui = open({
    width: 180,
    height: 300,
    x: 101,
    y: 245,
    side: true,
    wrappingText:
      "Review the access settings before sharing this project with other people.",
  });
  const panelBounds = ui.control(panel).bounds;
  expect(panelBounds.left).toBeGreaterThanOrEqual(11.99);
  expect(panelBounds.right).toBeCloseTo(95);
  expect(panelBounds.bottom).toBeLessThanOrEqual(288.01);
  expect(heightOf(panelBounds)).toBeGreaterThan(100);
  expect(ui.control(apply).bounds.bottom).toBeLessThanOrEqual(
    panelBounds.bottom + 0.01,
  );
});

test("center attachment preserves the requested viewport margin on its cross axis", () => {
  const ui = open({ x: 3, edge: 24 });
  expect(ui.control(panel).bounds.left).toBeCloseTo(24);
});

test("attached transform origin follows the panel edge after a flip", () => {
  const reference = open({ side: true, x: 320 }).control(panel).bounds;
  const scaled = open({
    side: true,
    x: 320,
    scale: 0.5,
    attachedOrigin: true,
  }).control(panel).bounds;
  expect(scaled.right).toBeCloseTo(reference.right);
  expect(scaled.top).toBeCloseTo(reference.top);
  expect(widthOf(scaled)).toBeCloseTo(60);
  expect(heightOf(scaled)).toBeCloseTo(40);
});

test("attached popup stays in the anchor's keyboard order and restores focus", () => {
  const ui = mountAttachment(defaults);
  ui.key("Tab");
  expect(ui.control(trigger).focused).toBe(true);
  ui.key("Enter");
  expect(ui.control(panel).id).toBeDefined();
  ui.key("Tab");
  expect(ui.control(apply).focused).toBe(true);
  ui.key("Escape");
  expect(ui.visible(panel)).toBe(false);
  expect(ui.control(trigger).focused).toBe(true);
});

test("programmatic close from a focused panel action restores opener focus", () => {
  const ui = open();
  ui.focus(apply);
  ui.key("Enter");
  expect(ui.visible(panel)).toBe(false);
  expect(ui.control(trigger).focused).toBe(true);
});

for (const slug of ["anchored-popover", "anchored-popover--side"]) {
  test(`Gallery preview ${slug} toggles its panel and dismisses it`, () => {
    const ui = mountRetainedPreview(slug);
    const review = target("button", "Review settings");
    const reminders = target("switch", "Review reminders");
    clickAndSettle(ui, review);
    expect(ui.control(reminders).checked).toBe("on");
    ui.click(reminders);
    expect(ui.control(reminders).checked).toBe("off");
    clickAndSettle(ui, target("button", "Done"));
    expect(ui.visible(reminders)).toBe(false);
  });
}

test("moving an open anchor reuses panel measurement across flips", () => {
  const ui = open();
  for (const offset of [10, 110, 140, -25]) {
    const before = ui.attachmentLayoutRuns();
    ui.translateAttachmentAnchor(0, offset);
    const anchor = ui.control(trigger).bounds;
    const popup = ui.control(panel).bounds;
    expect(anchor.top).toBeCloseTo(defaults.y + offset);
    if (anchor.bottom + 6 + 80 <= defaults.height - defaults.edge) {
      expect(popup.top).toBeCloseTo(anchor.bottom + 6);
    } else {
      expect(popup.bottom).toBeCloseTo(anchor.top - 6);
    }
    expect(ui.attachmentLayoutRuns() - before).toBeLessThanOrEqual(1);
  }
});

test("moving a side anchor reflows and regrows the panel like a fresh layout", () => {
  const settings = {
    width: 220,
    x: 22,
    side: true,
    wrappingText: "Review the access settings before sharing this project.",
  };
  const ui = open(settings);
  for (const x of [70, 94, 125, 145, 22]) {
    ui.translateAttachmentAnchor(x - settings.x, 0);
    const fresh = open({ ...settings, x });
    for (const item of [panel, apply]) {
      expect(ui.control(item).bounds).toEqual(fresh.control(item).bounds);
    }
  }
});

test("a moving unused anchor leaves the open panel and its layout untouched", () => {
  const ui = open();
  const initial = ui.control(panel).bounds;
  const other = target("button", "Other");
  for (const x of [8, 12.5, 0]) {
    const before = ui.attachmentLayoutRuns();
    ui.translateOtherAnchor(x);
    expect(ui.control(other).bounds.left).toBeCloseTo(x);
    expect(ui.control(panel).bounds).toEqual(initial);
    expect(ui.attachmentLayoutRuns() - before).toBe(0);
  }
  ui.translateAttachmentAnchor(0, 20);
  expect(ui.control(panel).bounds.top).toBeCloseTo(initial.top + 20);
});

test("Tab and Shift+Tab traverse popup controls between the anchor and its sibling", () => {
  const ui = open();
  ui.focus(trigger);
  ui.key("Tab");
  expect(ui.control(apply).focused).toBe(true);
  ui.key("Tab");
  expect(ui.control(target("button", "Other")).focused).toBe(true);
  ui.key("Tab", ["shift"]);
  expect(ui.control(apply).focused).toBe(true);
  ui.key("Tab", ["shift"]);
  expect(ui.control(trigger).focused).toBe(true);
});

test("two open popovers only lay out the panel whose anchor moved", () => {
  const ui = open();
  ui.openCompanion();
  const companion = target("dialog", "Companion");
  const original = ui.control(panel).bounds;
  const originalCompanion = ui.control(companion).bounds;
  let before = ui.attachmentLayoutRuns();
  ui.translateAttachmentAnchor(0, 12);
  expect(ui.control(panel).bounds.top).toBeCloseTo(original.top + 12);
  expect(ui.control(companion).bounds).toEqual(originalCompanion);
  expect(ui.attachmentLayoutRuns() - before).toBe(1);
  before = ui.attachmentLayoutRuns();
  ui.translateOtherAnchor(30);
  expect(ui.control(companion).bounds.left).toBeGreaterThan(originalCompanion.left);
  expect(ui.control(panel).bounds.top).toBeCloseTo(original.top + 12);
  expect(ui.attachmentLayoutRuns() - before).toBe(1);
});

test("a nested panel follows its moving parent and stays in the inner anchor's tab order", () => {
  const ui = open({ nested: true });
  ui.openCompanion();
  const inside = target("button", "Inside");
  const companion = target("dialog", "Companion");
  ui.focus(inside);
  ui.key("Tab");
  expect(ui.control(target("button", "Inspect")).focused).toBe(true);
  ui.key("Tab");
  expect(ui.control(apply).focused).toBe(true);
  for (const y of [14, -10]) {
    const before = ui.attachmentLayoutRuns();
    ui.translateAttachmentAnchor(0, y);
    expect(ui.control(companion).bounds.top).toBeCloseTo(ui.control(inside).bounds.top);
    expect(ui.control(companion).bounds.left).toBeCloseTo(ui.control(inside).bounds.right + 4);
    expect(ui.attachmentLayoutRuns() - before).toBe(2);
  }
});


test("moving anchors before opening does no layout and opening uses the latest position", () => {
  const ui = mountAttachment(defaults);
  const before = ui.attachmentLayoutRuns();
  ui.translateAttachmentAnchor(9, 14);
  ui.translateOtherAnchor(11);
  expect(ui.attachmentLayoutRuns()).toBe(before);
  ui.click(trigger);
  expect(ui.control(panel).bounds.top).toBeCloseTo(ui.control(trigger).bounds.bottom + 6);
});
