import { expect, test } from "bun:test";
import {
  mountSegments,
  mountToggleGroup,
  type ControlState,
  type Session,
} from "../generated";
import { target } from "./fixtures";

const radio = (label: string) => target("radio", label);
const button = (label: string) => target("button", label);
const width = ({ bounds }: ControlState) => bounds.right - bounds.left;
const focused = (ui: Session, label: string) =>
  expect(ui.control(button(label)).focused, label).toBe(true);

test("equal segments distribute width and preserve hit targets on resize", () => {
  const ui = mountSegments(true, false);
  const track = ui.control(target("radiogroup", "Appearance"));
  expect(width(track)).toBe(480);
  const light = ui.control(radio("Light"));
  const dark = ui.control(radio("Dark"));
  const system = ui.control(radio("System settings"));
  expect(Math.abs(width(light) - width(dark))).toBeLessThanOrEqual(1);
  expect(Math.abs(width(light) - width(system))).toBeLessThanOrEqual(1);
  expect(track.bounds.right - system.bounds.right).toBeLessThanOrEqual(4);

  const x = dark.bounds.right - 6;
  const y = dark.bounds.top + Math.min(width(dark), 12);
  ui.pressAt(x, y);
  ui.releaseAt(x, y);
  expect(ui.selectedSegments().appearance).toBe(1);
  ui.key("ArrowRight");
  expect(ui.selectedSegments().appearance).toBe(2);
  expect(ui.control(radio("System settings")).focused).toBe(true);

  ui.resize(180, 260);
  const narrow = ui.control(radio("System settings"));
  expect(narrow.id).toBe(system.id);
  expect(
    Math.abs(width(ui.control(radio("Light"))) - width(narrow)),
  ).toBeLessThanOrEqual(1);
  expect(narrow.bounds.right).toBeLessThanOrEqual(160);

  ui.resize(520, 260);
  ui.setEqualSegments(false);
  expect(width(ui.control(radio("System settings")))).toBeGreaterThan(
    width(ui.control(radio("Dark"))) + 20,
  );
});

test("custom segments skip a disabled item and retain a single tab stop in RTL", () => {
  const ui = mountSegments(false, true);
  expect(width(ui.control(target("radiogroup", "View")))).toBe(120);
  const list = ui.control(radio("List"));
  const grid = ui.control(radio("Grid"));
  const columns = ui.control(radio("Columns"));
  expect(grid.disabled).toBe(true);
  expect(Math.abs(width(list) - width(grid))).toBeLessThanOrEqual(1);
  expect(Math.abs(width(list) - width(columns))).toBeLessThanOrEqual(1);
  ui.focus(radio("Light"));
  expect(ui.control(radio("Dark")).bounds.left).toBeLessThan(
    ui.control(radio("Light")).bounds.left,
  );
  ui.key("ArrowLeft");
  expect(ui.selectedSegments().appearance).toBe(1);
  ui.key("Tab");
  expect(ui.control(radio("List")).focused).toBe(true);
  ui.key("ArrowRight");
  expect(ui.selectedSegments().custom).toBe(2);
  expect(ui.control(radio("Columns")).focused).toBe(true);
  ui.key("Tab");
  focused(ui, "After");
  ui.focus(radio("List"));
  expect(ui.control(radio("List")).focused).toBe(true);
  expect(ui.selectedSegments().custom).toBe(2);
  ui.key("Tab");
  focused(ui, "After");
  ui.keyDown("Tab", ["shift"]);
  expect(ui.control(radio("Columns")).focused).toBe(true);
});

test("toolbar owns the tab stop for a nested toggle group", () => {
  const ui = mountToggleGroup();
  for (let i = 0; i < 4; i++) ui.key("Tab");
  focused(ui, "Fit");
  for (const label of ["Guides", "Preview", "Fit", "Guides"]) {
    ui.key("ArrowRight");
    focused(ui, label);
  }
  ui.key("Tab");
  focused(ui, "Close");
  ui.keyDown("Tab", ["shift"]);
  focused(ui, "Guides");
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
  ui.key("Tab");
  focused(ui, "Before");
  ui.key("Tab");
  focused(ui, "Bold");
  ui.key("ArrowUp");
  focused(ui, "Reset");
  ui.key("ArrowRight");
  focused(ui, "Bold");
  ui.key("Space");
  ui.key("ArrowDown");
  focused(ui, "Italic style");
  ui.key("Space");
  expect(ui.toggleGroupState()).toMatchObject({
    bold: true,
    italics: true,
    changes: 2,
  });
  ui.key("Tab");
  focused(ui, "After");
  ui.keyDown("Tab", ["shift"]);
  focused(ui, "Italic style");
  ui.disableItalicToggle();
  ui.click(button("Bold"));
  ui.key("ArrowRight");
  focused(ui, "Reset");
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
  expect(Math.abs(width(bold) - width(italics))).toBeLessThan(1);
  expect(Math.abs(width(bold) - width(action))).toBeLessThan(1);
  ui.click(button("Preview"));
  expect(ui.toggleGroupState().preview).toBe(true);
  expect(ui.control(button("Preview")).pressed).toBe("on");
});
