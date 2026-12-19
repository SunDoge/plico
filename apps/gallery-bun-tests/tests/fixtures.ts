import { expect, test } from "bun:test";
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

/** Click in order, resolving each target against the resulting frame. */
export function clickEach(ui: Pick<TreeSession, "click">, ...controls: Target[]) {
  for (const control of controls) ui.click(control);
}

/** Sample a specific point in the transition without waiting for it to settle. */
export function clickAndAdvance(ui: Pick<TreeSession, "click" | "advance">, control: Target, ns: number) {
  ui.click(control);
  ui.advance(ns);
}

/** Strings check an exposed label. Role-based targets also require nonempty bounds. */
function expectPresence(present: boolean) {
  return (ui: Pick<TreeSession, "visible" | "hasText">, ...items: (string | Target)[]) => {
    for (const item of items) {
      const actual = typeof item === "string" ? ui.hasText(item) : ui.visible(item);
      expect(actual, JSON.stringify(item)).toBe(present);
    }
  };
}

export const expectShown = expectPresence(true);
export const expectHidden = expectPresence(false);

/** Send each key separately, without advancing the virtual clock between them. */
export function pressKeys(ui: Pick<TreeSession, "key">, ...keys: string[]) {
  for (const key of keys) ui.key(key);
}

/** Wait for keyboard-driven transitions before checking the final state. */
export function keyAndSettle(ui: Pick<TreeSession, "key" | "settle">, key: string) {
  ui.key(key);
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
