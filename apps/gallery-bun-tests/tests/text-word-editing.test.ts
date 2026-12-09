import { expect, test } from "bun:test";
import { type KeyModifier } from "../generated";
import { startFilenameEdit } from "../support/editor";

const word: KeyModifier = process.platform === "darwin" ? "alt" : "control";

test("word deletion skips punctuation, groups identifiers and stops at each Han character", () => {
  const ui = startFilenameEdit("报告 draft_v2!");
  ui.key("End");
  ui.key("Backspace", [word]);
  ui.key("Backspace", [word]);
  ui.typeText("件");
  ui.key("Enter");
  expect(ui.filenameState().name).toBe("报件");
});

test("word motion extends from the original anchor and replaces a single kana", () => {
  const ui = startFilenameEdit("code名前カナ");
  ui.key("Home");
  ui.key("ArrowRight", [word]);
  ui.key("ArrowRight", [word]);
  ui.key("ArrowRight", [word]);
  ui.key("ArrowRight", [word, "shift"]);
  ui.typeText("片");
  ui.key("Enter");
  expect(ui.filenameState().name).toBe("code名前片ナ");
});

test("word-forward deletion is one undo step including skipped separators", () => {
  const ui = startFilenameEdit("草稿 - beta_2!");
  ui.key("Home");
  ui.key("ArrowRight", [word]);
  ui.key("ArrowRight", [word]);
  ui.key("Delete", [word]);
  ui.key("z", ["primary"]);
  ui.typeText("本");
  ui.key("Enter");
  expect(ui.filenameState().name).toBe("草稿本 - beta_2!");
});

test("visual word arrows follow the direction of the edited paragraph", () => {
  const ui = startFilenameEdit("שלום עולם");
  ui.key("Home");
  ui.key("ArrowLeft", [word, "shift"]);
  ui.typeText("חדש");
  ui.key("Enter");
  expect(ui.filenameState().name).toBe("חדש עולם");
});

test("word selection keeps decomposed accents and emoji sequences intact", () => {
  const ui = startFilenameEdit("e\u0301quipe👨‍👩‍👧‍👦報\u{E0100}告");
  ui.key("Home");
  ui.key("ArrowRight", [word]);
  ui.key("ArrowRight", [word, "shift"]);
  ui.typeText("文");
  ui.key("Enter");
  expect(ui.filenameState().name).toBe("e\u0301quipe文告");
});
