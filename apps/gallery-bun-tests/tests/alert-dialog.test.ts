import { widthOf } from "../support/geometry";
import { expect, test } from "bun:test";
import { mountAlert } from "../generated";
import { target } from "./fixtures";

const title = "Delete notes?";
const deleteAlert = {
  title,
  message: "You can't undo this.",
  buttons: ["Cancel", "Delete"],
  width: 720,
  height: 520,
};

test("Escape dismisses an alert dialog with its title and does not confirm", () => {
  const ui = mountAlert(deleteAlert);
  expect(ui.control(target("alertdialog", title)).id).toBeDefined();
  expect(ui.alertState().actions).toEqual([]);
  ui.key("Escape");
  expect(ui.alertState()).toEqual({ open: false, actions: [-2] });
});

test("an outside click leaves the alert open and issues no action", () => {
  const ui = mountAlert(deleteAlert);
  ui.pressAt(4, 4);
  ui.releaseAt(4, 4);
  expect(ui.alertState()).toEqual({ open: true, actions: [] });
  expect(ui.control(target("button", "Delete")).focused).toBe(true);
});

test("the alert describes itself, focuses the default action and restores the opener", () => {
  const title = "Save changes?";
  const message = "The file was edited.";
  const ui = mountAlert({
    title,
    message,
    buttons: ["Cancel", "Save"],
    width: 480,
    height: 340,
    opener: true,
  });
  const ask = target("button", "Ask");
  ui.click(ask);
  expect(ui.control(target("alertdialog", title)).describedBy).toEqual([
    ui.control(target("label", message)).id,
  ]);
  expect(ui.control(target("button", "Save")).focused).toBe(true);
  ui.key("Tab");
  expect(ui.control(target("button", "Cancel")).focused).toBe(true);
  ui.key("Enter");
  expect(ui.alertState().actions).toEqual([0]);
  expect(ui.control(ask).focused).toBe(true);
  ui.click(ask);
  ui.key("Enter");
  expect(ui.alertState().actions).toEqual([0, 1]);
});

const actions = ["Cancel", "Shut Them Down", "Keep Running"];
for (const [width, buttons] of [
  [900, ["Cancel", "Delete"]],
  [900, actions],
  [300, actions],
  [200, ["Cancel", "An extremely long action that cannot fit on a single row"]],
] as const) {
  test(`alert width follows its actions at ${width} pixels: ${buttons.join(", ")}`, () => {
    const title = "Quit?";
    const ui = mountAlert({
      title,
      message:
        "One message long enough that it wraps onto lines of its own in the alert rather than widening it to the whole window.",
      buttons: [...buttons],
      width,
      height: 520,
    });
    const panel = ui.control(target("alertdialog", title)).bounds;
    const panelWidth = widthOf(panel);
    const bounds = buttons.map(
      (button) => ui.control(target("button", button)).bounds,
    );
    for (const b of bounds) {
      expect(b.left).toBeGreaterThanOrEqual(panel.left);
      expect(b.right).toBeLessThanOrEqual(panel.right + 0.5);
      expect(b.bottom).toBeLessThanOrEqual(panel.bottom + 0.5);
    }
    const first = bounds[0];
    const last = bounds[bounds.length - 1];
    if (width <= 300) {
      expect(Math.abs(panelWidth - (width - 40))).toBeLessThan(1);
      expect(first.bottom).toBeLessThanOrEqual(last.top);
    } else {
      expect(first.top).toBe(last.top);
      if (buttons.length === 2)
        expect(Math.abs(panelWidth - 300)).toBeLessThan(1);
      else {
        expect(panelWidth).toBeGreaterThan(300);
        expect(panelWidth).toBeLessThan(600);
      }
    }
  });
}

test("a destructive action is never the dialog's default", () => {
  const ui = mountAlert({ ...deleteAlert, destructive: [1] });
  expect(ui.control(target("button", "Cancel")).focused).toBe(true);
  ui.key("Enter");
  expect(ui.alertState()).toEqual({ open: false, actions: [0] });
});

test("an alert with only destructive actions waits for an explicit choice", () => {
  const ui = mountAlert({
    ...deleteAlert,
    buttons: ["Delete"],
    destructive: [0],
    opener: true,
  });
  const ask = target("button", "Ask");
  ui.click(ask);
  expect(ui.control(target("alertdialog", title)).focused).toBe(true);
  ui.key("Enter");
  expect(ui.alertState()).toEqual({ open: true, actions: [] });
  ui.key("Tab");
  expect(ui.control(target("button", "Delete")).focused).toBe(true);
  ui.key("Enter");
  expect(ui.alertState()).toEqual({ open: false, actions: [0] });
  expect(ui.control(ask).focused).toBe(true);
});
