import { test } from "bun:test";
import { mountRetainedGallery, mountRetainedPreview, type Target, type TreeSession } from "../generated";

/** Give each test a fresh preview, mounted only when Bun runs the case. */
export function testPreview(slug: string, name: string, run: (ui: TreeSession) => void) {
  test(name, () => run(mountRetainedPreview(slug)));
}

/** Use when only the final state matters. Keep animation samples on the virtual clock. */
export function clickAndSettle(ui: Pick<TreeSession, "click" | "settle">, control: Target) {
  ui.click(control);
  ui.settle();
}

export function target(role: string, label: string): Target {
  return { role, label };
}

export const hz120 = 8_333_333;

export const button = (label: string) => target("button", label);
export const radio = (label: string) => target("radio", label);

/** Open a Gallery route through its real sidebar without skipping navigation. */
export function mountGalleryPage(route: Target | string, viewport?: [number, number]) {
  const ui = mountRetainedGallery();
  if (viewport) ui.resize(...viewport);
  ui.click(typeof route === "string" ? target("treeitem", route) : route);
  return ui;
}
