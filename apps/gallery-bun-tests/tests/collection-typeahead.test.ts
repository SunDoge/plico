import { expect } from "bun:test";
import { target, testPreview } from "./fixtures";

testPreview("grid-view", "virtual grid keeps a multiword prefix for 999 ms between letters", (ui) => {
  ui.focus(target("list", "Projects"));
  ui.key("p");
  ui.advance(999_000_000);
  for (const ch of "roject 7") ui.key(ch);
  expect(ui.control(target("listitem", "Project 7")).selected).toBe(true);
});

testPreview("tree", "tree starts a new search at exactly one second of virtual time", (ui) => {
  ui.focus(target("treeitem", "lib.rs"));
  ui.key("w");
  expect(ui.control(target("treeitem", "widgets.rs")).focused).toBe(true);
  ui.advance(1_000_000_000);
  ui.key("s");
  expect(ui.control(target("treeitem", "src")).focused).toBe(true);
});

testPreview("grid-view", "an initial space leaves type-to-select idle and repeated letters cycle", (ui) => {
  ui.focus(target("list", "Projects"));
  ui.key(" ");
  ui.key("p");
  expect(ui.control(target("listitem", "Project 2")).selected).toBe(true);
  ui.key("P", ["shift"]);
  expect(ui.control(target("listitem", "Project 3")).selected).toBe(true);
});
