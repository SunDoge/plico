import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { keyTo } from "../support/interaction";
import { button, target } from "./fixtures";

test.each([360, 740])("keyboard editing stays with the active suggestion field at %ipx", width => {
  const ui = mountRetainedPreview("search--choose");
  ui.resize(width, 540);
  const search = target("textbox", "Search");
  const combo = (label: string) => target("combobox", label);
  const font = combo("Font"), city = combo("City"), tags = combo("Tags");
  const field = ui.control(font).bounds;
  const location = ui.control(city).bounds;
  if (width === 360) expect(location.top).toBeGreaterThan(field.top);
  else expect(location.top).toBe(field.top);
  ui.click(search);
  ui.typeText("draft");
  ui.key("Escape");
  expect(ui.control(search).value).toBe("");
  ui.click(font);
  ui.typeText("unknown");
  keyTo(ui, "Tab", city);
  expect(ui.control(font).value).toBe("Helvetica");
  ui.typeText("L");
  expect(ui.controls("option").map(item => item.label)).toEqual(["Lisbon", "London", "Berlin"]);
  ui.key("ArrowDown");
  ui.key("ArrowDown");
  ui.key("Enter");
  expect(ui.control(city)).toMatchObject({ value: "London", focused: true, expanded: false });
  keyTo(ui, "Tab", tags);
  ui.typeText("design,go,custom,");
  expect(ui.controls("button").filter(item => item.label === "Remove go").length).toBe(1);
  expect(ui.visible(button("Remove design"))).toBe(true);
  expect(ui.visible(button("Remove custom"))).toBe(true);
  ui.key("Backspace");
  expect(ui.visible(button("Remove custom"))).toBe(false);
  ui.typeText("perf");
  const tagsList = ui.control(target("listbox", "Tags"));
  expect(tagsList.bounds.left).toBeLessThan(ui.control(tags).bounds.left);
  ui.key("ArrowDown");
  ui.key("Enter");
  expect(ui.visible(button("Remove performance"))).toBe(true);
  expect(ui.control(tags).focused).toBe(true);
  expect(ui.control(city).value).toBe("London");
});

test("combo popup tracks its editor and pointer choices preserve focus", () => {
  const ui = mountRetainedPreview("combobox");
  const font = target("combobox", "Font");
  const arrow = button("Show options");
  const options = () => ui.controls("option").map(item => item.label);

  ui.click(arrow);
  expect(ui.control(font)).toMatchObject({ focused: true, expanded: true });
  expect(options()).toEqual(["Inter", "Instrument Sans", "IBM Plex Mono"]);
  expect(ui.control(font).controls).toEqual(ui.controls("listbox").map(item => item.id));

  ui.click(arrow);
  expect(ui.control(font)).toMatchObject({ focused: true, expanded: false });
  expect(options()).toEqual([]);
  ui.click(arrow);
  ui.key("ArrowDown");
  expect(ui.control(font).activeDescendant).toBe(ui.control(target("option", "Inter")).id);
  ui.click(target("option", "IBM Plex Mono"));
  expect(ui.control(font)).toMatchObject({ value: "IBM Plex Mono", focused: true, expanded: false });
  expect(options()).toEqual([]);
});

test("autocomplete keeps committed text and suppresses suggestions during IME preedit", () => {
  const ui = mountRetainedPreview("autocomplete");
  const city = target("combobox", "City");
  ui.click(city);
  ui.imePreedit("To");
  expect(ui.controls("option")).toEqual([]);
  ui.imeCommit("To");
  expect(ui.controls("option").map(item => item.label)).toEqual(["Tokyo", "Kyoto"]);
  ui.key("Escape");
  expect(ui.control(city)).toMatchObject({ value: "To", expanded: false, focused: true });
  ui.key("Enter");
  expect(ui.control(city).value).toBe("To");
});
