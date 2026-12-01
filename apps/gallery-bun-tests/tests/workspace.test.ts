import { expect, test } from "bun:test";
import { mountWorkspace } from "../generated";
import { target } from "./fixtures";

const button = (label: string) => target("button", label);

test("workspace keeps preferences project-local through save, archive and restore", () => {
  const ui = mountWorkspace();
  ui.semanticClick(target("checkbox", "Save automatically"));
  expect(ui.workspaceState().projects[0]).toMatchObject({
    draftAutosave: true,
    savedAutosave: false,
  });
  ui.semanticClick(button("Save changes"));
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
