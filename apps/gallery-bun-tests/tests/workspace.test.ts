import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { button, target } from "./fixtures";

test("workspace keeps preferences project-local through save, archive and restore", () => {
  const ui = mountRetainedGallery();
  ui.semanticClick(target("checkbox", "Save automatically"));
  expect(ui.workspaceState().projects[0]).toMatchObject({
    draftAutosave: true,
    savedAutosave: false,
  });
  ui.semanticClick(button("Save changes"));
  expect(ui.workspaceState().projects[0].savedAutosave).toBe(true);
  ui.click(target("treeitem", "Component browser"));
  expect(ui.visible(target("combobox", "Component browser"))).toBe(true);
  ui.click(target("treeitem", "Workspace"));
  expect(ui.control(target("checkbox", "Save automatically")).checked).toBe("on");
  expect(ui.workspaceState().projects[0].savedAutosave).toBe(true);
  ui.semanticClick(button("Docs"));
  expect(ui.workspaceState().selected).toBe(2);
  expect(ui.workspaceState().projects[1].draftAutosave).toBe(false);
  for (let i = 0; i < 3; i++) ui.semanticClick(button("Archive project"));
  expect(
    ui.workspaceState().projects.every((project) => project.archived),
  ).toBe(true);
  ui.semanticClick(button("Restore projects"));
  const state = ui.workspaceState();
  expect(state.projects.every((project) => !project.archived)).toBe(true);
  expect(state.projects[0].savedAutosave).toBe(true);
  expect(state.selected).toBe(1);
});
