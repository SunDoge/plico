import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { button, clickEach, target } from "./fixtures";

const checkbox = (name: string) => target("checkbox", name);
const link = (name: string) => target("link", name);

test.each(["LTR", "RTL"])("%s groups reflect member state and paths open one level at a time", direction => {
  const ui = mountRetainedPreview("breadcrumbs--groups-and-paths");
  ui.resize(640, 450);
  if (direction === "RTL") ui.click(checkbox("Right to left"));
  ui.settle();
  const members = ["Mail", "Calendar", "Messages"];
  const header = checkbox("Notifications");
  const checks = () => [header, ...members.map(checkbox)].map(item => ui.control(item).checked);
  expect(checks()).toEqual(["mixed", "on", "off", "off"]);
  const parent = ui.control(header).bounds;
  const child = ui.control(checkbox("Mail")).bounds;
  const indent = direction === "RTL" ? parent.right - child.right : child.left - parent.left;
  expect(indent).toBe(24);
  ui.click(header);
  expect(checks()).toEqual(["on", "on", "on", "on"]);
  ui.click(checkbox("Calendar"));
  expect(checks()).toEqual(["mixed", "on", "off", "on"]);
  clickEach(ui, header, header);
  expect(checks()).toEqual(["off", "off", "off", "off"]);

  ui.focus(link("Users"));
  ui.key("Enter");
  expect(ui.visible(link("Users"))).toBe(false);
  expect(ui.visible(link("Macintosh HD"))).toBe(true);
  for (const folder of ["ada", "Documents", "Reports"]) {
    ui.click(button("Open " + folder));
    expect(ui.visible(link(folder))).toBe(false);
    expect(ui.hasText(folder)).toBe(true);
  }
  expect(ui.visible(button("Open Reports"))).toBe(false);
  expect(ui.visible(link("Documents"))).toBe(true);
  ui.click(link("Macintosh HD"));
  expect(ui.visible(button("Open Users"))).toBe(true);
  expect(ui.visible(link("ada"))).toBe(false);
});
