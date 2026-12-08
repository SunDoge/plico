import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

const field = target("textbox", "Project name");

test("keyboard copy, cut and paste use this window's clipboard", () => {
  const ui = mountRetainedPreview("text-input");
  const other = mountRetainedPreview("text-input");
  ui.focus(field);
  ui.key("a", ["primary"]);
  ui.typeText("手紙 📝");
  ui.key("a", ["primary"]);
  ui.key("c", ["primary"]);
  expect(ui.clipboard()).toBe("手紙 📝");
  ui.key("x", ["primary"]);
  expect(ui.control(field).value).toBe("");
  expect(ui.clipboard()).toBe("手紙 📝");
  ui.key("v", ["primary"]);
  expect(ui.control(field).value).toBe("手紙 📝");
  expect(other.clipboard()).toBe("");
  other.setClipboard("another window");
  expect(ui.clipboard()).toBe("手紙 📝");
});

test("the native input menu copies, cuts and pastes using the same clipboard as shortcuts", () => {
  const ui = mountRetainedPreview("text-input");
  ui.focus(field);
  ui.key("a", ["primary"]);
  ui.typeText("selection");
  ui.key("a", ["primary"]);
  const choose = (label: string) => {
    ui.key("F10", ["shift"]);
    expect(ui.menu()).toContain(label);
    ui.chooseMenuItem([label]);
  };
  choose("Copy");
  expect(ui.clipboard()).toBe("selection");
  choose("Cut");
  expect(ui.control(field).value).toBe("");
  ui.setClipboard("replacement");
  choose("Paste");
  expect(ui.control(field).value).toBe("replacement");
});

test("rich clipboard data is snapshotted and a plain copy replaces all representations", () => {
  const ui = mountRetainedPreview("text-input");
  const bytes = new Uint8Array([0, 255]);
  const data = {
    text: "plain", html: "<b>plain</b>",
    formats: { "application/x-note": bytes },
    files: ["/tmp/note.txt"], image: {width: 1, height: 1, rgba: new Uint8Array([0, 1, 2, 255])},
  };
  ui.setClipboardData(data);
  bytes.fill(4);
  const stored = ui.clipboardData();
  expect(stored.formats?.["application/x-note"]).toEqual(new Uint8Array([0, 255]));
  expect(stored.image?.rgba).toEqual(data.image.rgba);
  expect(stored.files).toEqual(data.files);
  expect(stored.html).toBe(data.html);
  ui.focus(field);
  ui.key("a", ["primary"]);
  ui.key("v", ["primary"]);
  expect(ui.control(field).value).toBe("plain");
  ui.key("a", ["primary"]);
  ui.key("c", ["primary"]);
  expect(ui.clipboardData()).toEqual({text: "plain"});
});

test("a native paste choice is ignored after the captured text selection changes", () => {
  const ui = mountRetainedPreview("text-input");
  ui.focus(field);
  ui.key("a", ["primary"]);
  ui.setClipboard("replacement");
  ui.key("ContextMenu");
  expect(ui.menu()).toContain("Paste");
  ui.key("Home");
  ui.chooseMenuItem(["Paste"]);
  expect(ui.control(field).value).toBe("Plico");
  expect(ui.menu()).toBeNull();
});
