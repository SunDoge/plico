import { expect, test } from "bun:test";
import { mountRetainedPreview, previewNames } from "../generated";
import { checkFrames } from "../support/frames";
import { centerOf } from "../support/geometry";
import { target } from "./fixtures";

const slugs = previewNames();
// Public slugs and their primary accessible labels form the documentation contract.
const previewLabels = new Map<string, string>([
  ["alert", "Storage is nearly full Free up space to continue uploading."],
  ["alert--activity-log", "Upload activity"],
  ["alert--tones", "Saved Your changes are ready."],
  ["alert-dialog", "Archive project"],
  ["animated-list", "Item 1"],
  ["anchored-popover", "Review settings"],
  ["anchored-popover--side", "Right to left"],
  ["avatar", "Robin Chen"],
  ["badge", "Synced"],
  ["badge--tones", "Failed"],
  ["button", "Add one"],
  ["button--appearances", "Standard"],
  ["button--disabled", "Standard"],
  ["net-image", "Coast photograph"],
  ["net-image--vector", "Plico logo"],
  ["router-navigation", "Project overview"],
  ["toast", "Save project"],
  ["tree", "src"],
  ["audio-waveform", "Stereo amplitude waveform"],
  ["chart-donut", "Platform shares"],
  ["chart-latency", "Latency in milliseconds"],
  ["chart-live", "Live samples"],
  ["chart-sales", "Sales by month"],
  ["chart-scatter", "Weight and fuel use of cars"],
  ["chart-stacked-area", "Stacked visits"],
  ["chart-streaming", "Three live waveforms"],
  ["chart-symlog", "Signed changes"],
  ["chart-time", "Measurements by time"],
  ["checkbox", "Accept the terms"],
  ["checkbox--states", "Select all files"],
  ["checkbox-group", "Mail"],
  ["decimal-input", "Amount"],
  ["drag-area", "Move marker"],
  ["drag-area--task-board", "To do"],
  ["draggable", "Fling card"],
  ["draggable--free", "Free drag handle"],
  ["editable-text", "release-notes.md"],
  ["editable-text--card", "Project card"],
  ["fieldset", "Delivery preferences"],
  ["find-bar", "Find"],
  ["form", "Project name"],
  ["breadcrumbs", "Projects"],
  ["breadcrumbs--groups-and-paths", "Macintosh HD"],
  ["sidebar", "Mailboxes"],
  ["navigation-menu", "Overview"],
  ["toolbar", "Open"],
  ["property-field", "1024 px"],
  ["search", "Search projects"],
  ["calendar", "Calendar language"],
  ["calendar--meeting", "Due date"],
  ["color-picker", "Saturation and brightness"],
  ["color-well", "Accent color"],
  ["calendar--pseudo-locales", "Pseudo-locale"],
  ["date-input", "Publish date"],
  ["date-range-input", "Travel dates"],
  ["range-calendar", "Select a stay"],
  ["one-time-code-input", "One-time code"],
  ["preview-card", "Project summary"],
  ["scrub-area", "Drag to adjust"],
  ["shortcut-recorder", "Record shortcut"],
  ["time-input", "Start time hours"],
  ["search--choose", "Font"],
  ["combobox", "Font"],
  ["autocomplete", "City"],
  ["token-field", "Tags"],
  ["number-input", "Copies"],
  ["numeric-text", "0"],
  ["numeric-text--formatted", "120 ms"],
  ["timeline", "A timeline"],
  ["keyframes", "Moving card"],
  ["keyframes--cubic-bezier", "Wind fade"],
  ["menu", "Actions"],
  ["loading-indicators", "Pause animations"],
  ["liquid-action", "Deliver"],
  ["liquid-buttons", "Play"],
  ["liquid-cards", "Regular glass"],
  ["liquid-navigation", "Daily view"],
  ["liquid-overlays", "Actions"],
  ["liquid-toggles", "Notifications"],
  ["slide-to-confirm", "Slide to confirm"],
  ["meter", "Disk usage"],
  ["meter--indicators", "Ada Lovelace"],
  ["native-menu", "Desktop menu"],
  ["notification", "Dismiss notification"],
  ["popover", "Quick settings"],
  ["progress", "Upload"],
  ["progress--activity", "Receiving"],
  ["progress-ring", "Completion"],
  ["range-slider", "Price minimum"],
  ["rating", "Rating"],
  ["scroll", "Horizontal cards"],
  ["scroll--visibility", "Scroll viewport"],
  ["scroll--focus-ring", "Commands"],
  ["slider", "Volume"],
  ["slider--range", "Price maximum"],
  ["slider--stepped", "Volume"],
  ["slider--stepped-range", "Price minimum"],
  ["slider--vertical", "Volume"],
  ["stepper", "Copies"],
  ["switch", "Notifications"],
  ["switch--states", "Audit log"],
  ["text-area", "Notes"],
  ["text-input", "Project name"],
  ["text-input--states", "Workspace name"],
  ["select", "Release channel"],
  ["select--checkmarks", "Fruit"],
  ["select--long-labels", "Release channel"],
  ["segmented", "Period"],
  ["segmented--equal-width", "Time range"],
  ["tabs", "Project"],
  ["tabs--period", "Period"],
  ["tabs--sakuga-streak", "Project"],
  ["button--sakuga-impact", "Confirm"],
  ["checkbox--sakuga-slash", "Remember me"],
  ["progress--sakuga-storm", "Play"],
  ["radio--sakuga-pop", "Small"],
  ["rating--sakuga-stars", "Rating"],
  ["slider--sakuga-speed", "Volume"],
  ["switch--sakuga-splash", "Notifications"],
  ["text-input--sakuga-dust", "Message"],
  ["toast--sakuga-streak", "Notify"],
  ["tooltip--sakuga-speech", "Help"],
  ["tooltip", "Export"],
  ["tooltip--popup", "Settings"],
  ["grid-view", "Project 1"],
  ["data-table", "Build 1"],
  ["data-table--sectioned", "Run 1"],
  ["outline", "src"],
  ["outline-table", "src"],
  ["table", "Router"],
  ["variable-virtual-list", "Build 1"],
  ["virtual-list", "Build 1"],
]);

test("Gallery exposes preview slugs and variants", () => {
  expect(slugs).toContain("select--long-labels");
  expect(new Set(slugs).size).toBe(slugs.length);
  expect(slugs).toEqual(expect.arrayContaining([...previewLabels.keys()]));
  expect(() => mountRetainedPreview("missing-preview")).toThrow(
    "unknown Gallery preview",
  );
});

for (const slug of slugs) {
  test(`mounts preview ${slug}`, () => {
    const ui = mountRetainedPreview(slug);
    const label = previewLabels.get(slug);
    if (label !== undefined) {
      expect(ui.controls().some(node => node.label === label
        && node.bounds.right > node.bounds.left
        && node.bounds.bottom > node.bounds.top)).toBe(true);
    }
  });
}

test("the text input preview keeps its 220-pixel editor centered at the default size", () => {
  const ui = mountRetainedPreview("text-input");
  const { left, top, right, bottom } = ui.control(target("textbox", "Project name")).bounds;
  expect(Math.abs(right - left - 220)).toBeLessThan(1);
  expect(Math.abs(right + left - 800)).toBeLessThan(1);
  expect(Math.abs(top + bottom - 600)).toBeLessThan(1);
  expect(bottom - top).toBeLessThan(60);
});

test("progress advances monotonically with virtual time and completes", () => {
  const ui = mountRetainedPreview("progress--sakuga-storm");
  const progress = target("slider", "Upload completion");
  ui.click(target("button", "Play"));
  const value = () => ui.control(progress).numericValue ?? NaN;
  expect(value()).toBe(0);
  checkFrames(
    ui,
    { contract: "upload progress", frames: 210, frameNs: 17_000_000 },
    value,
    (previous, current) => {
      expect(current.value).toBeGreaterThanOrEqual(previous.value);
      expect(current.value).toBeLessThanOrEqual(1);
    },
  );
  expect(value()).toBe(1);
  expect(ui.visible(target("label", "Complete ✓"))).toBe(true);
});

test("retained button preview increments, resets, and ignores a disabled button", () => {
  const ui = mountRetainedPreview("button");
  const click = (label: string) => {
    ui.clickAt(...centerOf(ui.control(target("button", label))));
  };
  expect(ui.hasText("Count: 0")).toBe(true);
  click("Add one");
  click("Add one");
  expect(ui.hasText("Count: 2")).toBe(true);
  click("Unavailable");
  expect(ui.hasText("Count: 2")).toBe(true);
  click("Reset");
  expect(ui.hasText("Count: 0")).toBe(true);
});

test("one-time code preview completes once a filtered IME commit fills the editor", () => {
  const ui = mountRetainedPreview("one-time-code-input");
  ui.focus(target("textbox", "One-time code"));
  ui.imePreedit("１２");
  expect(ui.hasText("Code complete")).toBe(false);
  ui.imeCommit("１２３-456");
  expect(ui.hasText("Code complete")).toBe(true);
  ui.key("Backspace");
  expect(ui.hasText("Code complete")).toBe(false);
});

test("preview card stays interactive while the pointer crosses the anchor gap", () => {
  const ui = mountRetainedPreview("preview-card");
  ui.movePointer(...centerOf(ui.control(target("button", "Project summary"))));
  ui.advance(500_000_000);
  expect(ui.hasText("Pin project")).toBe(false);
  ui.advance(250_000_000);
  ui.settle();
  const pin = target("button", "Pin project");
  ui.movePointer(...centerOf(ui.control(pin)));
  ui.advance(350_000_000);
  ui.click(pin);
  expect(ui.hasText("Unpin")).toBe(true);
});

test("scrubbing a label changes its adjacent value", () => {
  const ui = mountRetainedPreview("scrub-area");
  const [x, y] = centerOf(ui.control(target("label", "Drag to adjust")));
  ui.pressAt(x, y);
  ui.movePointer(x + 20, y);
  ui.releaseAt(x + 20, y);
  expect(ui.hasText("Opacity 90%")).toBe(true);
});
