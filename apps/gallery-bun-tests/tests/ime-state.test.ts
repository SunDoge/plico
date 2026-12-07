import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

test("the host sees the IME caret and directed UTF-16 composition ranges", () => {
  const ui = mountRetainedPreview("text-area");
  const notes = target("textbox", "Notes");
  expect(ui.imeState()).toBeNull();
  ui.focus(notes);
  ui.key("a", ["primary"]);
  ui.typeText("表😀");
  const initial = ui.imeState()!;
  expect(initial).toMatchObject({
    surroundingText: "表😀",
    selection: { anchor: 3, head: 3 },
    multiline: true,
  });
  expect(initial.caret.bottom).toBeGreaterThan(initial.caret.top);
  ui.imePreedit("😀あ", { anchor: 3, head: 2 });
  expect(ui.imeState()).toMatchObject({
    surroundingText: "表😀",
    marked: { anchor: 3, head: 6 },
    selection: { anchor: 6, head: 5 },
  });
  expect(() => ui.imePreedit("😀", { anchor: 1, head: 2 })).toThrow();
  expect(ui.imeState()?.marked).toEqual({ anchor: 3, head: 6 });
  ui.imeCommit("字");
  expect(ui.control(notes).value).toBe("表😀字");
  expect(ui.imeState()?.marked).toBeUndefined();
  expect(ui.imeState()?.selection).toEqual({ anchor: 4, head: 4 });
});
