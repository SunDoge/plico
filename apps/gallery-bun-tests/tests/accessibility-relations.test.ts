import { expect, test } from "bun:test";
import { tapCenter } from "../support/interaction";
import { mountCheckout } from "../generated";
import { target } from "./fixtures";

const label = (name: string) => target("label", name);
const textbox = (name: string) => target("textbox", name);
const consent = target("checkbox", "Save payment method");

test("captions rename, focus and activate their declared controls", () => {
  const ui = mountCheckout();
  const card = textbox("Card number");
  const original = ui.control(card);
  expect(original.relations?.labelledBy).toBe(
    ui.control(label("Card number")).id,
  );
  tapCenter(ui, ui.control(label("Card number")));
  expect(ui.control(card)).toMatchObject({ focused: true, id: original.id });
  ui.typeText("4242");
  expect(ui.checkoutState().card).toBe("4242");
  tapCenter(ui, ui.control(label("Find a receipt")));
  expect(ui.control(textbox("Find a receipt")).search).toBe(true);
  ui.typeText("gift");
  expect(ui.checkoutState().search).toBe("gift");
  ui.updateCheckout({ caption: "Billing card" });
  expect(ui.control(textbox("Billing card")).id).toBe(original.id);
  const { left, right, top, bottom } = ui.control(label("Save payment method")).bounds;
  ui.pressAt((left + right) / 2, (top + bottom) / 2);
  expect(ui.checkoutState().consent).toBe(false);
  ui.releaseAt(1, 1);
  expect(ui.checkoutState().consent).toBe(false);
  tapCenter(ui, ui.control(label("Save payment method")));
  expect(ui.checkoutState().consent).toBe(true);
  tapCenter(ui, ui.control(label("Save payment method")));
  expect(ui.checkoutState().consent).toBe(false);
  ui.updateCheckout({ disabled: true });
  expect(ui.control(consent).disabled).toBe(true);
  tapCenter(ui, ui.control(label("Save payment method")));
  expect(ui.checkoutState().consent).toBe(false);
});

test("linked descriptions include hidden help and memoized relationships", () => {
  const ui = mountCheckout();
  const card = textbox("Card number");
  const original = ui.control(card);
  const error = ui.control(label("Check the card number."));
  expect(original.invalid).toBe(true);
  expect(original.relations?.errorMessages).toEqual([error.id]);
  expect(original.describedBy).toHaveLength(2);
  expect(original.relations?.description).toBe(
    "The card number is required.\nCheck the card number.\nDigits only. Keep the card nearby.\nUsed for verification.",
  );
  ui.updateCheckout({ invalid: false });
  const valid = ui.control(card);
  expect(valid.invalid).toBe(false);
  expect(valid.relations?.errorMessages).toEqual([]);
  expect(valid.relations?.description).toBe(
    "Digits only. Keep the card nearby.\nUsed for verification.",
  );
  expect(valid.describedBy).toHaveLength(1);
  expect(ui.control(consent).id).toBeDefined();

  ui.updateCheckout({ linked: false });
  const number = textbox("Number");
  expect(ui.control(number).relations).toBeUndefined();
  expect(ui.control(number).describedBy).toEqual([]);
  tapCenter(ui, ui.control(label("Card number")));
  expect(ui.control(number).focused).toBe(false);
});
