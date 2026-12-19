import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { button, clickAndAdvance, clickEach, target } from "./fixtures";

test.each([760, 1120])("the streamed Note keeps the reply width at %d px", width => {
  const ui = mountRetainedGallery();
  ui.resize(width, 820);
  ui.scroll(112, 680, 0, 450);
  ui.advance(300_000_000);
  ui.click(target("treeitem", "Markdown chat"));
  const reply = ui.control(target("group", "Reply")).bounds;
  const noteBody = () => ui.controls("label")
    .find(({ label }) => label?.startsWith("A good streaming reply"))?.label;
  let initialWidth: number | undefined;
  let previousLength = 0;
  let changes = 0;
  let wrapped = false;

  for (let frame = 0; frame < 130; frame++) {
    ui.advance(16_000_000);
    const body = noteBody();
    if (!body || body.length === previousLength) continue;

    const bounds = ui.placedTextBounds(body);
    const title = ui.placedTextBounds("Note");
    const bodyWidth = bounds.right - bounds.left;
    initialWidth ??= bodyWidth;
    expect(bodyWidth).toBeGreaterThan((reply.right - reply.left) * 0.85);
    expect(Math.abs(bodyWidth - initialWidth)).toBeLessThanOrEqual(1);
    expect(bounds.top).toBeGreaterThanOrEqual(title.bottom);
    wrapped ||= bounds.bottom - bounds.top > 1.5 * (title.bottom - title.top);
    previousLength = body.length;
    changes++;
  }

  expect(changes).toBeGreaterThan(10);
  expect(wrapped).toBe(true);

  clickEach(ui, target("checkbox", "Follow reply"), target("radio", "At once"));
  clickAndAdvance(ui, button("Send remaining"), 16_000_000);
  expect(ui.hasText("Complete")).toBe(true);
  const body = noteBody();
  expect(body).toContain("inside one shaped text node.");
  const bounds = ui.placedTextBounds(body!);
  expect(Math.abs(bounds.right - bounds.left - initialWidth!)).toBeLessThanOrEqual(1);
});
