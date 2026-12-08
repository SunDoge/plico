import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { target } from "./fixtures";

test("virtual grid keeps a multiword prefix for 999 ms between letters", () => {
  const ui = mountRetainedPreview("grid-view");
  ui.focus(target("list", "Projects"));
  ui.key("p");
  ui.advance(999_000_000);
  for (const ch of "roject 7") ui.key(ch);
  expect(ui.control(target("listitem", "Project 7")).selected).toBe(true);
});

test("tree starts a new search at exactly one second of virtual time", () => {
  const ui = mountRetainedPreview("tree");
  ui.focus(target("treeitem", "lib.rs"));
  ui.key("w");
  expect(ui.control(target("treeitem", "widgets.rs")).focused).toBe(true);
  ui.advance(1_000_000_000);
  ui.key("s");
  expect(ui.control(target("treeitem", "src")).focused).toBe(true);
});

test("an initial space leaves type-to-select idle and repeated letters cycle", () => {
  const ui = mountRetainedPreview("grid-view");
  ui.focus(target("list", "Projects"));
  ui.key(" ");
  ui.key("p");
  expect(ui.control(target("listitem", "Project 2")).selected).toBe(true);
  ui.key("P", ["shift"]);
  expect(ui.control(target("listitem", "Project 3")).selected).toBe(true);
});
