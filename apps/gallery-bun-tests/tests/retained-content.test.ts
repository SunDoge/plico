import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, target } from "./fixtures";

test("feedback showcases keep their action and toggle behavior", () => {
  const tags = mountRetainedPreview("tag");
  tags.click(button("Remove Rust"));
  expect(tags.hasText("Rust")).toBe(false);
  tags.click(button("Restore tag"));
  expect(tags.hasText("Rust")).toBe(true);

  const chips = mountRetainedPreview("chip");
  const notes = button("Release notes");
  expect(chips.control(notes).pressed).toBe("on");
  chips.click(notes);
  expect(chips.control(notes).pressed).toBe("off");

  const empty = mountRetainedPreview("empty-state");
  empty.click(button("Add project"));
  expect(empty.hasText("Project created")).toBe(true);
});

test("pagination and modal expose semantic state and let the keyboard act on it", () => {
  const pages = mountRetainedPreview("pagination");
  expect(pages.control(button("Page 1")).currentPage).toBe(true);
  pages.click(button("Next page"));
  expect(pages.control(button("Page 2")).currentPage).toBe(true);
  pages.click(button("Page 5"));
  expect(pages.control(button("Page 5")).currentPage).toBe(true);
  expect(pages.control(button("Next page")).disabled).toBe(true);

  const dialog = mountRetainedPreview("modal");
  dialog.click(button("Open dialog"));
  expect(dialog.visible(target("dialog", "Workspace"))).toBe(true);
  dialog.key("Escape");
  expect(dialog.control(button("Open dialog")).focused).toBe(true);
  dialog.click(button("Open dialog"));
  dialog.click(button("Done"));
  expect(dialog.visible(target("dialog", "Workspace"))).toBe(false);
});

test("settings and ruby previews preserve their visible content and layout", () => {
  const settings = mountRetainedPreview("settings");
  const enable = target("switch", "Enable");
  expect(settings.control(enable).checked).toBe("on");
  settings.click(enable);
  expect(settings.control(enable).checked).toBe("off");

  const ruby = mountRetainedPreview("ruby-text");
  const annotation = ruby.placedTextBounds("PLEE-koh");
  const base = ruby.placedTextBounds("Plico");
  expect(annotation.bottom).toBeLessThanOrEqual(base.top);
  expect(base.top).toBe(ruby.placedTextBounds("Gallery").top);
});
