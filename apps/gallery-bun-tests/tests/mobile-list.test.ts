import { expect, test } from "bun:test";
import { mountRetainedPreview } from "../generated";
import { combinations } from "../support/cases";
import { heightOf, widthOf } from "../support/geometry";
import { button, radio } from "./fixtures";

test.each(combinations({ look: ["Cupertino", "Material"], viewport: [320, 480] }))(
  "grouped mobile list ($look, width $viewport)",
  ({ look, viewport }) => {
    const ui = mountRetainedPreview("mobile-list");
    ui.resize(viewport, 480);
    ui.click(radio(look));
    const first = button("Downloads, On this device");
    const second = button("Archive");
    const row = ui.control(first).bounds;
    const plain = ui.control(second).bounds;
    const apple = look === "Cupertino";
    expect(heightOf(plain)).toBeCloseTo(apple ? 44 : 56);
    expect(row.bottom).toBeCloseTo(plain.top);
    expect(ui.hasText("›")).toBe(apple);
    expect(ui.hasText("Library")).toBe(true);
    expect(ui.hasText("12")).toBe(true);
    ui.click(first);
    expect(ui.hasText("Selected: Downloads")).toBe(true);
    ui.focus(second);
    ui.key("Enter");
    expect(ui.hasText("Selected: Archive")).toBe(true);
    const width = widthOf(row);
    ui.click(radio(apple ? "Material" : "Cupertino"));
    expect(widthOf(ui.control(first)) - width).toBeCloseTo(apple ? 32 : -32);
  },
);
