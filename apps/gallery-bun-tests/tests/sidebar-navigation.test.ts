import { expect, test } from "bun:test";
import { mountMailSidebar, mountSidebarChoices } from "../generated";
import { target } from "./fixtures";

const tree = target("tree", "Mail");
const item = (name: string) => target("treeitem", name);

test("sidebar typeahead cycles matches and keeps focus on the container", () => {
  const ui = mountMailSidebar();
  ui.settle();
  const id = ui.control(tree).id;
  ui.key("Tab");
  ui.key("Tab");
  expect(ui.control(tree).focused).toBe(true);
  for (const selected of ["Archive", "Activity", "Archive"]) {
    ui.key("a");
    expect(ui.mailSidebarState().selected).toBe(selected);
    expect(ui.control(tree)).toMatchObject({
      id,
      focused: true,
      activeDescendant: ui.control(item(selected)).id,
    });
  }
  ui.advance(2_000_000_000);
  ui.key("a");
  expect(ui.mailSidebarState().selected).toBe("Activity");
  ui.key("r");
  expect(ui.mailSidebarState().selected).toBe("Archive");
});

test("keyboard navigation reveals selection and skips headings and disabled rows", () => {
  const ui = mountMailSidebar();
  ui.settle();
  const initial = ui.control(tree);
  const invoices = item("Invoices");
  expect(ui.control(invoices).bounds.bottom).toBeGreaterThan(
    initial.bounds.bottom,
  );
  ui.key("Tab");
  ui.key("Tab");
  ui.key("End");
  ui.settle();
  expect(ui.mailSidebarState().selected).toBe("Invoices");
  expect(ui.control(tree)).toMatchObject({ id: initial.id, focused: true });
  const end = ui.control(invoices);
  expect(end.bounds.bottom).toBeLessThanOrEqual(initial.bounds.bottom + 1);
  expect(end.treeLevel).toBe(2);
  expect(ui.control(item("Labels")).treeLevel).toBe(1);
  ui.key("ArrowUp");
  expect(ui.mailSidebarState().selected).toBe("Activity");
  ui.key("Home");
  expect(ui.mailSidebarState().selected).toBe("Inbox");
  ui.key("Tab");
  expect(ui.control(target("button", "After")).focused).toBe(true);
});

test("assistive collapse keeps focus and clears the unmounted active item", () => {
  const ui = mountMailSidebar();
  ui.settle();
  const id = ui.control(tree).id;
  ui.key("Tab");
  ui.key("Tab");
  for (const expanded of [false, false]) {
    ui.setExpanded("Mailboxes", expanded);
    expect(ui.mailSidebarState().open).toBe(false);
    const current = ui.control(tree);
    expect(current).toMatchObject({ id, focused: true });
    expect(current.activeDescendant).toBeUndefined();
  }
  ui.key("ArrowDown");
  expect(ui.mailSidebarState().selected).toBe("Invoices");
  ui.setExpanded("Mailboxes", true);
  expect(ui.mailSidebarState().open).toBe(true);
  expect(ui.control(tree)).toMatchObject({ id, focused: true });
});

test("bound sidebar choices retain identity after reordering and badges activate the row", () => {
  const ui = mountSidebarChoices();
  const accounts = target("tree", "Accounts");
  const original = ui.control(accounts).activeDescendant;
  expect(original).toBeDefined();
  const { left, right, top, bottom } = ui.placedTextBounds("12");
  const x = (left + right) / 2;
  const y = (top + bottom) / 2;
  for (let i = 0; i < 2; i++) {
    ui.pressAt(x, y);
    ui.releaseAt(x, y);
    ui.settle();
    expect(ui.sidebarChoiceState()).toEqual({ selected: "work", changes: 1 });
  }
  const work = ui.control(accounts).activeDescendant;
  expect(work).toBeDefined();
  expect(work).not.toBe(original);
  ui.reverseSidebarChoices();
  ui.settle();
  expect(ui.control(accounts).activeDescendant).toBe(work);
  ui.key("ArrowDown");
  ui.settle();
  expect(ui.control(accounts).activeDescendant).toBe(original);
  expect(ui.sidebarChoiceState().changes).toBe(2);
});
