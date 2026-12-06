import { expect, test } from "bun:test";
import { mountMailSidebar, mountPreview, mountRetainedPreview } from "../generated";
import { checkFrames, checkHandoff } from "../support/frames";
import { button, hz120, target } from "./fixtures";

for (const reduced of [false, true]) {
  test(`keyed row retarget and landing, reduced motion ${reduced}`, () => {
    const ui = mountPreview("animated-list");
    ui.setReducedMotion(reduced);
    const row = button("Remove item 1");
    const remove = button("Remove item 4");
    const sample = () => {
      const live = ui.controls("button").filter(c => c.label === row.label && !c.disabled);
      expect(live).toHaveLength(1);
      return { id: live[0]!.id, bounds: live[0]!.bounds };
    };
    const start = sample();
    ui.click(button("Add"));
    if (reduced) {
      const destination = sample();
      expect(destination.bounds.top).toBeGreaterThan(start.bounds.top);
      ui.advance(hz120);
      expect(sample()).toEqual(destination);
    } else {
      expect(sample()).toEqual(start);
    }
    ui.advance(125_000_000);
    const middle = sample();
    expect(middle.id).toBe(start.id);
    expect(middle.bounds.top).toBeGreaterThan(start.bounds.top);
    checkHandoff(sample, () => ui.click(remove), (before, after) => {
      expect(after).toEqual(reduced ? start : before);
    });
    checkFrames(ui, {contract: "returning row", frames: 32, frameNs: hz120}, sample,
      (previous, current) => {
        expect(current.value.id).toBe(start.id);
        expect(current.value.bounds.top).toBeLessThanOrEqual(previous.value.bounds.top);
        expect(current.value.bounds.top).toBeGreaterThanOrEqual(start.bounds.top);
        expect(previous.value.bounds.top - current.value.bounds.top).toBeLessThanOrEqual(2);
        expect(ui.controls("button").filter(c => c.label === remove.label && !c.disabled)).toBeEmpty();
        if (current.elapsedNs >= 250_000_000 || reduced) expect(current.value).toEqual(start);
      });
    expect(ui.visible(remove)).toBe(false);
  });

  for (const [slug, opener, content] of [
    ["select", target("combobox", "Release channel"), target("option", "Beta")],
    ["menu", button("Actions"), target("menuitem", "Duplicate")],
    ["popover", button("Quick settings"), target("switch", "Notifications")],
  ] as const) {
    test(`${slug} accepts immediate reopen, reduced motion ${reduced}`, () => {
      const ui = slug === "select" ? mountPreview(slug) : mountRetainedPreview(slug);
      ui.setReducedMotion(reduced);
      const count = () => ui.controls(content.role).filter(c => c.label === content.label && !c.disabled).length;
      const anchor = ui.control(opener).bounds;
      for (const delay of [hz120, 4 * hz120]) {
        ui.click(opener);
        expect(count()).toBe(1);
        ui.advance(delay);
        ui.key("Escape");
        expect(count()).toBe(0);
        expect(ui.control(opener)).toMatchObject({focused: true, disabled: false, bounds: anchor});
      }
      ui.settle();
      expect(count()).toBe(0);
    });
  }

  for (const [slug, role] of [["tabs--period", "tab"], ["segmented", "radio"]] as const) {
    test(`${slug} selection follows rapid retargets, reduced motion ${reduced}`, () => {
      const ui = mountPreview(slug);
      ui.setReducedMotion(reduced);
      const original = ui.controls(role).map(c => [c.id, c.bounds]);
      for (const label of ["Month", "Week"]) {
        ui.click(target(role, label));
        const verify = () => {
          const items = ui.controls(role);
          expect(items.filter(c => c.selected).map(c => c.label)).toEqual([label]);
          expect(items.map(c => [c.id, c.bounds])).toEqual(original);
          expect(ui.control(target(role, label)).focused).toBe(true);
        };
        verify();
        ui.advance(hz120);
        verify();
      }
    });
  }

  test(`sidebar keyboard retarget keeps one active descendant, reduced motion ${reduced}`, () => {
    const ui = mountMailSidebar();
    ui.setReducedMotion(reduced);
    const tree = target("tree", "Mail");
    ui.focus(tree);
    for (const [key, name] of [["End", "Invoices"], ["Home", "Inbox"]]) {
      ui.key(key);
      const selected = ui.control(target("treeitem", name));
      expect(ui.control(tree)).toMatchObject({focused: true, activeDescendant: selected.id});
      expect(ui.controls("treeitem").filter(c => c.selected).map(c => c.id)).toEqual([selected.id]);
      ui.advance(hz120);
    }
  });
}
