import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { combinations } from "../support/cases";
import { heightOf, widthOf } from "../support/geometry";
import { radio, target } from "./fixtures";

test.each(combinations({ look: ["Cupertino", "Material"], input: ["pointer", "keyboard"] }))(
  "mobile switch geometry, activation and reversal ($look, $input)",
  ({ look, input }) => {
    const ui = mountRetainedPreview("mobile-switch");
    ui.click(radio(look));
    const toggle = target("switch", "Notifications");
    const control = ui.control(toggle);
    expect(widthOf(control)).toBe(look === "Cupertino" ? 51 : 52);
    expect(heightOf(control)).toBe(look === "Cupertino" ? 31 : 32);
    expect(control.checked).toBe("off");
    ui.focus(toggle);
    for (const [count, checked] of [[1, "on"], [2, "off"]] as const) {
      if (input === "pointer") ui.click(toggle);
      else ui.key("Space");
      expect(ui.control(toggle).checked).toBe(checked);
      expect(ui.hasText(`Changes: ${count}`)).toBe(true);
      ui.advance(60_000_000);
      expect(ui.framePending()).toBe(true);
    }
    ui.settle();
    expect(ui.framePending()).toBe(false);
    expect(ui.control(toggle).id).toBe(control.id);
  },
);
