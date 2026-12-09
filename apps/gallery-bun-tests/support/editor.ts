import { mountEditableFilename, type Target, type TreeSession } from "../generated";

export function startFilenameEdit(name: string) {
  const ui = mountEditableFilename(name);
  ui.key("Tab");
  ui.key("Enter");
  return ui;
}

/** Find the caret through actual pointer hits so fallback font metrics can vary. */
export function findCaretHit(
  ui: Pick<TreeSession, "control" | "clickAt" | "advance">,
  field: Target,
  position: number,
  step: number,
): [number, number] {
  const { left, right, top, bottom } = ui.control(field).bounds;
  const y = (top + bottom) / 2;
  for (let x = left + 1; x < right; x += step) {
    ui.clickAt(x, y);
    ui.advance(1_000_000_000);
    if (ui.control(field).textSelection?.[0] === position) return [x, y];
  }
  throw new Error(`Could not hit caret ${position} in "${field.label}"`);
}
