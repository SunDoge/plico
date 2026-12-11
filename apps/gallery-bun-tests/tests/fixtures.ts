import { mountRetainedGallery, type Target } from "../generated";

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
