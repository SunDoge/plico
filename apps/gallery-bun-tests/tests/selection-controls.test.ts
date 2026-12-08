import { centerOf, widthOf } from "../support/geometry";
import { expectFocus, keyTo } from "../support/interaction";
import { expect, test } from "bun:test";
import {
  mountRetainedPreview,
  mountSegments,
  mountToggleGroup,
} from "../generated";
import { button, radio, target } from "./fixtures";

test("equal segments distribute width and preserve hit targets on resize", () => {
  const ui = mountSegments(true, false);
  const track = ui.control(target("radiogroup", "Appearance"));
  expect(widthOf(track)).toBe(480);
  const light = ui.control(radio("Light"));
  const dark = ui.control(radio("Dark"));
  const system = ui.control(radio("System settings"));
  expect(Math.abs(widthOf(light) - widthOf(dark))).toBeLessThanOrEqual(1);
  expect(Math.abs(widthOf(light) - widthOf(system))).toBeLessThanOrEqual(1);
  expect(track.bounds.right - system.bounds.right).toBeLessThanOrEqual(4);

  const x = dark.bounds.right - 6;
  const y = dark.bounds.top + Math.min(widthOf(dark), 12);
  ui.pressAt(x, y);
  ui.releaseAt(x, y);
  expect(ui.selectedSegments().appearance).toBe(1);
  ui.key("ArrowRight");
  expect(ui.selectedSegments().appearance).toBe(2);
  expectFocus(ui, radio("System settings"));

  ui.resize(180, 260);
  const narrow = ui.control(radio("System settings"));
  expect(narrow.id).toBe(system.id);
  expect(
    Math.abs(widthOf(ui.control(radio("Light"))) - widthOf(narrow)),
  ).toBeLessThanOrEqual(1);
  expect(narrow.bounds.right).toBeLessThanOrEqual(160);

  ui.resize(520, 260);
  ui.setEqualSegments(false);
  expect(widthOf(ui.control(radio("System settings")))).toBeGreaterThan(
    widthOf(ui.control(radio("Dark"))) + 20,
  );
});

test("custom segments skip a disabled item and retain a single tab stop in RTL", () => {
  const ui = mountSegments(false, true);
  expect(widthOf(ui.control(target("radiogroup", "View")))).toBe(120);
  const list = ui.control(radio("List"));
  const grid = ui.control(radio("Grid"));
  const columns = ui.control(radio("Columns"));
  expect(grid.disabled).toBe(true);
  expect(Math.abs(widthOf(list) - widthOf(grid))).toBeLessThanOrEqual(1);
  expect(Math.abs(widthOf(list) - widthOf(columns))).toBeLessThanOrEqual(1);
  ui.focus(radio("Light"));
  expect(ui.control(radio("Dark")).bounds.left).toBeLessThan(
    ui.control(radio("Light")).bounds.left,
  );
  ui.key("ArrowLeft");
  expect(ui.selectedSegments().appearance).toBe(1);
  keyTo(ui, "Tab", radio("List"));
  ui.key("ArrowRight");
  expect(ui.selectedSegments().custom).toBe(2);
  expectFocus(ui, radio("Columns"));
  keyTo(ui, "Tab", button("After"));
  ui.focus(radio("List"));
  expectFocus(ui, radio("List"));
  expect(ui.selectedSegments().custom).toBe(2);
  keyTo(ui, "Tab", button("After"));
  ui.keyDown("Tab", ["shift"]);
  expectFocus(ui, radio("Columns"));
});

test("toolbar owns the tab stop for a nested toggle group", () => {
  const ui = mountToggleGroup();
  for (let i = 0; i < 4; i++) ui.key("Tab");
  expectFocus(ui, button("Fit"));
  for (const label of ["Guides", "Preview", "Fit", "Guides"]) {
    keyTo(ui, "ArrowRight", button(label));
  }
  keyTo(ui, "Tab", button("Close"));
  ui.keyDown("Tab", ["shift"]);
  expectFocus(ui, button("Guides"));
  expect(ui.toggleGroupState()).toMatchObject({
    guides: false,
    preview: false,
  });
  expect(ui.control(target("toolbar", "Preview tools")).children).toContain(
    ui.control(target("group", "Overlay")).id,
  );
});

test("toggle group remembers focus and keeps bound values independent", () => {
  const ui = mountToggleGroup();
  keyTo(ui, "Tab", button("Before"));
  keyTo(ui, "Tab", button("Bold"));
  keyTo(ui, "ArrowUp", button("Reset"));
  keyTo(ui, "ArrowRight", button("Bold"));
  ui.key("Space");
  keyTo(ui, "ArrowDown", button("Italic style"));
  ui.key("Space");
  expect(ui.toggleGroupState()).toMatchObject({
    bold: true,
    italics: true,
    changes: 2,
  });
  keyTo(ui, "Tab", button("After"));
  ui.keyDown("Tab", ["shift"]);
  expectFocus(ui, button("Italic style"));
  ui.disableItalicToggle();
  ui.click(button("Bold"));
  keyTo(ui, "ArrowRight", button("Reset"));
  ui.key("Enter");
  expect(ui.toggleGroupState()).toMatchObject({
    actions: 1,
    bold: false,
    italics: true,
  });
});

test("toggle activates on release and exposes persistent pressed state", () => {
  const ui = mountToggleGroup();
  ui.key("Tab");
  ui.key("Tab");
  ui.keyDown(" ");
  expect(ui.toggleGroupState().bold).toBe(false);
  ui.keyUp(" ");
  expect(ui.toggleGroupState().bold).toBe(true);
  ui.keyDown(" ");
  ui.key("ArrowRight");
  ui.keyUp(" ");
  expect(ui.toggleGroupState()).toMatchObject({ bold: true, italics: false });
  const bold = ui.control(button("Bold"));
  const italics = ui.control(button("Italic style"));
  const action = ui.control(button("Reset"));
  expect(ui.control(target("group", "Style")).children).toEqual([
    bold.id,
    italics.id,
    action.id,
  ]);
  expect(bold.pressed).toBe("on");
  expect(italics.pressed).toBe("off");
  expect(action.pressed).toBeUndefined();
  expect(Math.abs(widthOf(bold) - widthOf(italics))).toBeLessThan(1);
  expect(Math.abs(widthOf(bold) - widthOf(action))).toBeLessThan(1);
  ui.click(button("Preview"));
  expect(ui.toggleGroupState().preview).toBe(true);
  expect(ui.control(button("Preview")).pressed).toBe("on");
});

test("retained checkbox group reports mixed selection and toggles all with Space", () => {
  const ui = mountRetainedPreview("checkbox-group");
  const header = target("checkbox", "Notifications");
  const mail = target("checkbox", "Mail");
  const calendar = target("checkbox", "Calendar");
  const states = () => [header, mail, calendar].map((item) => ui.control(item).checked);
  const group = ui.control(target("group", "Notifications"));
  expect(group.children).toEqual([ui.control(mail).id, ui.control(calendar).id]);
  expect(states()).toEqual(["mixed", "on", "off"]);
  ui.focus(header);
  ui.key(" ");
  expect(states()).toEqual(["on", "on", "on"]);
  ui.key(" ");
  expect(states()).toEqual(["off", "off", "off"]);
  ui.clickAt(...centerOf(ui.control(calendar)));
  expect(states()).toEqual(["mixed", "off", "on"]);
  ui.clickAt(...centerOf(ui.control(header)));
  expect(states()).toEqual(["on", "on", "on"]);
});

test("retained checkbox cancels a pointer drag and keeps a disabled checkbox unchanged", () => {
  const ui = mountRetainedPreview("checkbox--states");
  const mixed = target("checkbox", "Select all files");
  const required = target("checkbox", "Required");
  const [x, y] = centerOf(ui.control(mixed));
  ui.pressAt(x, y);
  ui.movePointer(2, 2);
  ui.releaseAt(2, 2);
  expect(ui.control(mixed).checked).toBe("mixed");
  ui.clickAt(x, y);
  expect(ui.control(mixed).checked).toBe("on");
  expect(ui.control(required).disabled).toBe(true);
  ui.clickAt(...centerOf(ui.control(required)));
  expect(ui.control(required).checked).toBe("on");
});
