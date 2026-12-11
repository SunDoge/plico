import { expect, test } from "bun:test";
import { mountRetainedGallery } from "../generated";
import { button, target } from "./fixtures";

function mountStudio() {
  const ui = mountRetainedGallery();
  ui.click(target("treeitem", "Interaction studio"));
  ui.advance(300_000_000);
  return ui;
}

test("onboarding waits before completing a task and can reset", () => {
  const ui = mountStudio();
  ui.click(button("Set up payments"));
  expect(ui.visible(button("Verifying payment setup"))).toBe(true);
  ui.advance(800_000_000);
  expect(ui.visible(button("Completed (4) ⌃"))).toBe(true);
  ui.click(button("Reset"));
  expect(ui.visible(button("Completed (3) ⌃"))).toBe(true);
});

test("verification accepts a pasted numeric code in one field", () => {
  const ui = mountStudio();
  ui.click(button("Verification"));
  ui.advance(300_000_000);
  ui.click(target("textbox", "Verification code"));
  ui.typeText("20a4861");
  ui.advance(550_000_000);
  expect(ui.hasText("That code didn’t work · 3 attempts left")).toBe(true);
  ui.advance(900_000_000);
  ui.typeText("20a4816");
  ui.advance(1_000_000_000);
  expect(ui.hasText("Welcome back, Maya")).toBe(true);
  expect(ui.hasText("✓  Verified")).toBe(true);
  ui.click(button("Switch account"));
  expect(ui.hasText("Check your email")).toBe(true);
});

test("onboarding playback updates the ring after the completed task moves", () => {
  const ui = mountStudio();
  ui.click(button("Present"));
  ui.advance(500_000_000);
  expect(ui.visible(button("Completed (3) ⌃"))).toBe(true);
  expect(ui.hasText("2 of 5 complete")).toBe(true);
  ui.advance(400_000_000);
  expect(ui.hasText("3 of 5 complete")).toBe(true);
  ui.advance(35_590_000_000);
  expect(ui.visible(button("Completed (5) ⌃"))).toBe(true);
  expect(ui.hasText("4 of 5 complete")).toBe(true);
  expect(ui.visible(button("Go to dashboard  →"))).toBe(false);
  ui.advance(1_070_000_000);
  expect(ui.hasText("5 of 5 complete")).toBe(true);
  expect(ui.visible(button("Go to dashboard  →"))).toBe(true);
});

test("code samples keep one tab selection and copy the active source", () => {
  const ui = mountStudio();
  ui.click(button("Code sample"));
  ui.advance(300_000_000);
  ui.click(target("radio", "Go"));
  ui.advance(300_000_000);
  expect(ui.hasText("client := pulse.New()")).toBe(true);
  expect(ui.hasText("import { Pulse } from '@pulse/node'")).toBe(false);
  ui.click(button("Copy"));
  ui.advance(450_000_000);
  expect(ui.visible(button("Copied"))).toBe(true);
  expect(ui.clipboard()).toContain("client := pulse.New()");
  ui.click(target("radio", "Node.js"));
  ui.advance(300_000_000);
  expect(ui.hasText("import { Pulse } from '@pulse/node'")).toBe(true);
  expect(ui.hasText("client := pulse.New()")).toBe(false);
  expect(ui.visible(button("Copy"))).toBe(true);
});

test("file selection deletes and restores the same entries", () => {
  const ui = mountStudio();
  ui.click(button("File selection"));
  ui.advance(300_000_000);
  const file = target("checkbox", "Brand guidelines.pdf");
  ui.click(file);
  ui.click(button("Delete"));
  expect(ui.visible(file)).toBe(false);
  ui.click(button("Undo"));
  expect(ui.visible(file)).toBe(true);
});

test("the surviving file moves continuously and undo reverses its position", () => {
  const ui = mountStudio();
  ui.click(button("File selection"));
  ui.advance(300_000_000);
  for (const name of ["Brand guidelines.pdf", "Landing page v3.fig", "Moodboard.png"]) {
    ui.click(target("checkbox", name));
  }
  const survivor = () => ui.placedTextBounds("Q4 budget.xlsx").top;
  const expanded = survivor();
  ui.click(button("Delete"));
  expect(survivor()).toBeCloseTo(expanded, 1);
  ui.advance(120_000_000);
  const mid = survivor();
  ui.advance(640_000_000);
  const folded = survivor();
  expect(folded).toBeLessThan(mid);
  expect(mid).toBeLessThan(expanded);
  ui.click(button("Undo"));
  expect(survivor()).toBeCloseTo(folded, 1);
  ui.advance(120_000_000);
  expect(survivor()).toBeGreaterThan(folded);
  ui.advance(640_000_000);
  expect(survivor()).toBeCloseTo(expanded, 1);
  expect(ui.hasText("3 selected")).toBe(true);

  ui.click(button("Delete"));
  ui.advance(80_000_000);
  const interrupted = survivor();
  ui.click(button("Undo"));
  expect(survivor()).toBeCloseTo(interrupted, 1);
  ui.advance(16_000_000);
  expect(survivor()).toBeLessThan(interrupted);
  ui.advance(760_000_000);
  expect(survivor()).toBeCloseTo(expanded, 1);
});

test("the sequence moves between chapters and manual selection stops it", () => {
  const ui = mountStudio();
  ui.click(button("Play sequence"));
  ui.advance(2_700_000_000);
  expect(ui.hasText("Check your email")).toBe(true);
  ui.click(button("Plan pause"));
  ui.advance(3_000_000_000);
  expect(ui.hasText("Pro plan")).toBe(true);
  expect(ui.visible(button("Play sequence"))).toBe(true);
});

test("each scene mounts and presentation can return to the Gallery", () => {
  const ui = mountStudio();
  for (const scene of [
    "Verification", "Code sample", "File selection", "Commute", "Checkout",
    "Media picker", "Weather", "Help center", "Plan pause", "Tab groups",
    "Recently deleted", "Breadcrumbs", "Chat", "API keys", "Document desk",
    "Writing suggestions", "Onboarding",
  ]) {
    ui.click(button(scene));
    ui.advance(300_000_000);
  }
  ui.click(button("Present"));
  ui.advance(300_000_000);
  expect(ui.visible(button("Present"))).toBe(false);
  ui.key("Escape");
  expect(ui.visible(button("Present"))).toBe(true);
});

test("commute shares keyboard selection with the route estimate and badge", () => {
  const ui = mountStudio();
  ui.click(button("Commute"));
  ui.advance(300_000_000);
  ui.focus(target("radio", "Drive"));
  ui.key("ArrowRight");
  expect(ui.hasText("16")).toBe(true);
  expect(ui.hasText("8:56 AM")).toBe(true);
  ui.key("ArrowRight");
  expect(ui.hasText("49")).toBe(true);
  expect(ui.hasText("9:29 AM")).toBe(true);
  ui.key("ArrowRight");
  ui.advance(250_000_000);
  expect(ui.hasText("Fastest")).toBe(true);
  expect(ui.hasText("15")).toBe(true);
  expect(ui.hasText("8:55 AM")).toBe(true);
});

test("the forecast slider covers the same hours as the canvas for mouse and keyboard", () => {
  const ui = mountStudio();
  ui.click(button("Weather"));
  ui.advance(300_000_000);
  const hour = target("slider", "Forecast hour");
  const heading = ui.placedTextBounds("Seoul");
  expect(ui.hasText("Partly cloudy")).toBe(true);
  ui.focus(hour);
  ui.key("End");
  expect(ui.control(hour).numericValue).toBe(24);
  expect(ui.hasText("24:00")).toBe(true);
  expect(ui.hasText("Windy")).toBe(true);
  expect(ui.placedTextBounds("Seoul")).toEqual(heading);
  ui.key("Home");
  expect(ui.control(hour).numericValue).toBe(0);
  expect(ui.hasText("00:00")).toBe(true);
  const { left, top, right, bottom } = ui.control(hour).bounds;
  ui.clickAt(left + (right - left) / 4, (top + bottom) / 2);
  expect(ui.control(hour).numericValue).toBe(6);
  expect(ui.hasText("06:00")).toBe(true);
});

test("selecting a project cover shows import progress before saving", () => {
  const ui = mountStudio();
  ui.click(button("Media picker"));
  ui.advance(300_000_000);
  ui.click(button("Shore"));
  expect(ui.hasText("Importing")).toBe(true);
  expect(ui.control(button("Save")).disabled).toBe(true);
  ui.advance(1_100_000_000);
  ui.click(button("Save"));
  expect(ui.hasText("Saved")).toBe(true);
});

test("presentation starts from its reference state and preserves manual changes", () => {
  const ui = mountStudio();
  ui.click(button("Completed (3) ⌃"));
  expect(ui.hasText("Create your store")).toBe(false);
  ui.click(button("Present"));
  ui.advance(100_000_000);
  expect(ui.visible(button("Completed (2) ⌃"))).toBe(true);
  expect(ui.hasText("Create your store")).toBe(true);
  ui.key("Escape");
  expect(ui.visible(button("Completed (3) ⌄"))).toBe(true);
  expect(ui.hasText("Create your store")).toBe(false);
});

test("chat reveals the same paragraph in place and can stop without restarting", () => {
  const ui = mountStudio();
  ui.click(button("Chat"));
  ui.advance(300_000_000);
  ui.click(target("textbox", "Message"));
  ui.typeText("What should I see in Kyoto?");
  ui.click(button("Send"));
  const answer = ui.controls("label").find(({ label }) => label?.startsWith("Usually from mid to late November."));
  expect(answer?.label).toContain("early December.");
  ui.advance(480_000_000);
  const during = ui.controls("label").find(({ id }) => id === answer?.id);
  expect(during?.bounds).toEqual(answer?.bounds);
  ui.click(button("Stop response"));
  expect(ui.visible(button("Send"))).toBe(true);
  ui.advance(800_000_000);
  expect(ui.controls("label").find(({ id }) => id === answer?.id)?.bounds).toEqual(answer?.bounds);
  expect(ui.visible(button("Stop response"))).toBe(false);
});

test("writing suggestions animate in and apply to the draft", () => {
  const ui = mountStudio();
  ui.click(button("Writing suggestions"));
  ui.advance(300_000_000);
  expect(ui.hasText("Facts removed   3")).toBe(false);
  ui.click(button("Review suggestions"));
  ui.advance(400_000_000);
  expect(ui.hasText("Facts removed   3")).toBe(true);
  expect(ui.hasText("we launched in early September")).toBe(true);
  ui.click(button("Discard"));
  ui.advance(400_000_000);
  expect(ui.hasText("Facts removed   3")).toBe(false);
  expect(ui.controls("label").some(({ label }) => label?.startsWith("October was honestly"))).toBe(true);
  ui.click(button("Review suggestions"));
  ui.advance(400_000_000);
  ui.click(button("Accept"));
  ui.advance(400_000_000);
  expect(ui.hasText("Facts removed   3")).toBe(false);
  expect(ui.controls("label").some(({ label }) => label?.startsWith("October set a new revenue record."))).toBe(true);
});

test("switching pause months updates both the date and the total", () => {
  const ui = mountStudio();
  ui.click(button("Plan pause"));
  ui.advance(300_000_000);
  ui.click(target("radio", "2 months"));
  ui.advance(300_000_000);
  expect(ui.hasText("Feb 14,")).toBe(true);
  expect(ui.hasText("You won’t be charged $24")).toBe(true);
  ui.click(button("Pause 2 months"));
  expect(ui.hasText("Paused")).toBe(true);
  ui.advance(300_000_000);
  ui.click(button("Resume now"));
  expect(ui.hasText("Paused")).toBe(false);
});

test("choosing a breadcrumb parent replaces both the title and the listing", () => {
  const ui = mountStudio();
  ui.click(button("Breadcrumbs"));
  ui.advance(300_000_000);
  expect(ui.hasText("OLV_H26_0142.jpg")).toBe(true);
  ui.click(button("Parent folders"));
  ui.advance(300_000_000);
  ui.click(button("Clients"));
  ui.advance(300_000_000);
  expect(ui.hasText("OLV_H26_0142.jpg")).toBe(false);
  expect(ui.hasText("Halden Coffee")).toBe(true);
  ui.click(button("Fieldwork"));
  expect(ui.hasText("OLV_H26_0142.jpg")).toBe(true);
});

test("breadcrumb playback carries the title from a list row into the path", () => {
  const ui = mountStudio();
  ui.click(button("Present"));
  ui.advance(26_145_000_000);
  const title = () => ui.placedTextBounds("Final selects");
  const row = title();
  ui.advance(100_000_000);
  const moving = title();
  ui.advance(220_000_000);
  const path = title();
  expect(moving.left).toBeGreaterThan(row.left);
  expect(moving.left).toBeLessThan(path.left);
  expect(moving.top).toBeLessThan(row.top);
  expect(moving.top).toBeGreaterThan(path.top);
  expect(ui.hasText("OLV_H26_0142.jpg")).toBe(true);
});

test("a key is readable only between Reveal and Done", () => {
  const ui = mountStudio();
  ui.click(button("API keys"));
  ui.advance(300_000_000);
  const panelHeader = button("+ Create key");
  const restingHeader = ui.control(panelHeader).bounds;
  const key = "demo_live_L7PtMP4c3D2tZE4bhwNEy0h";
  expect(ui.hasText(key)).toBe(false);
  ui.click(button("Reveal Mobile app"));
  ui.advance(300_000_000);
  expect(ui.hasText(key)).toBe(true);
  expect(ui.control(panelHeader).bounds).toEqual(restingHeader);
  ui.click(button("Copy"));
  expect(ui.visible(button("✓ Copied"))).toBe(true);
  const rowBefore = ui.placedTextBounds("Production server").top;
  ui.click(button("Done"));
  expect(ui.hasText(key)).toBe(false);
  expect(ui.placedTextBounds("Production server").top).toBeCloseTo(rowBefore, 1);
  ui.advance(90_000_000);
  const rowInMotion = ui.placedTextBounds("Production server").top;
  expect(rowInMotion).toBeLessThan(rowBefore);
  expect(ui.hasText(key)).toBe(false);
  ui.advance(210_000_000);
  expect(ui.placedTextBounds("Production server").top).toBeLessThan(rowInMotion);
  expect(ui.control(panelHeader).bounds).toEqual(restingHeader);
});

test("key playback masks before the next card starts to move", () => {
  const ui = mountStudio();
  ui.click(button("Present"));
  ui.advance(31_383_000_000);
  const key = "demo_live_L7PtMP4c3D2tZE4bhwNEy0h";
  const serverTop = () => ui.placedTextBounds("Production server").top;
  const expandedTop = serverTop();
  const header = ui.placedTextBounds("API keys");
  expect(ui.hasText(key)).toBe(true);
  ui.advance(510_000_000);
  expect(ui.hasText(key)).toBe(false);
  expect(serverTop()).toBeCloseTo(expandedTop, 1);
  ui.advance(400_000_000);
  expect(serverTop()).toBeLessThan(expandedTop);
  expect(ui.placedTextBounds("API keys")).toEqual(header);
  expect(ui.hasText(key)).toBe(false);
});

test("the plain FAQ retains arrow navigation and keyboard disclosure", () => {
  const ui = mountStudio();
  ui.click(button("Help center"));
  ui.advance(300_000_000);
  ui.focus(button("Is there a free trial?"));
  ui.key("ArrowDown");
  const plans = button("Can I change plans later?");
  expect(ui.control(plans).focused).toBe(true);
  ui.key("Enter");
  ui.advance(300_000_000);
  expect(ui.control(plans).expanded).toBe(true);
  expect(ui.controls("label").some(({ label }) => label?.includes("Compare plans"))).toBe(true);
});

test("the checkout keeps its header still and retries a declined payment with a different card", () => {
  const ui = mountStudio();
  ui.click(button("Checkout"));
  ui.advance(300_000_000);
  const heading = ui.placedTextBounds("Pay with card");
  ui.click(button("Subscribe"));
  expect(ui.visible(button("Processing…"))).toBe(true);
  ui.advance(700_000_000);
  expect(ui.hasText("Visa • 4242 was declined")).toBe(true);
  ui.click(button("Change"));
  ui.advance(240_000_000);
  expect(ui.placedTextBounds("Pay with card")).toEqual(heading);
  ui.click(button("Mastercard ending 8210"));
  ui.advance(240_000_000);
  expect(ui.hasText("Mastercard ending 8210")).toBe(true);
  expect(ui.hasText("Visa • 4242 was declined")).toBe(false);
  expect(ui.placedTextBounds("Pay with card")).toEqual(heading);
  ui.click(button("Subscribe"));
  ui.advance(700_000_000);
  expect(ui.hasText("Payment confirmed")).toBe(true);
});

test("browser tabs can be grouped and restored with their selection intact", () => {
  const ui = mountStudio();
  ui.click(button("Tab groups"));
  ui.advance(300_000_000);
  ui.click(button("Inspiration"));
  ui.click(button("Materials"));
  expect(ui.hasText("2 tabs selected")).toBe(true);
  const leadingEdge = () => ui.control(button("Inspiration")).bounds.left;
  const before = leadingEdge();
  ui.click(button("Group tabs"));
  ui.advance(80_000_000);
  expect(ui.visible(button("Inspiration"))).toBe(true);
  expect(ui.visible(button("Materials"))).toBe(true);
  const inFlight = leadingEdge();
  ui.advance(300_000_000);
  expect(ui.visible(button("Ungroup tabs"))).toBe(true);
  expect(ui.visible(button("Inspiration"))).toBe(true);
  expect(ui.visible(button("Materials"))).toBe(true);
  expect(inFlight).toBeGreaterThan(before);
  expect(inFlight).toBeLessThan(leadingEdge());
  ui.click(button("Ungroup tabs"));
  ui.advance(300_000_000);
  expect(ui.visible(button("Inspiration"))).toBe(true);
  expect(leadingEdge()).toBeCloseTo(before, 0);
  expect(ui.hasText("2 tabs selected")).toBe(true);
});

test("selecting two desk documents files both into the same folder and undoes them together", () => {
  const ui = mountStudio();
  ui.click(button("Document desk"));
  ui.advance(300_000_000);
  ui.click(button("Q4 budget"));
  ui.click(button("Pitch"));
  const folderTop = () => ui.control(button("Clients")).bounds.top;
  const restingTop = folderTop();
  ui.click(button("Clients"));
  expect(ui.hasText("2 files moved to Clients")).toBe(true);
  expect(ui.visible(button("Pitch"))).toBe(false);
  expect(ui.visible(button("Q4 budget"))).toBe(false);
  expect(folderTop()).toBeLessThan(restingTop);
  ui.advance(580_000_000);
  expect(folderTop()).toBeCloseTo(restingTop, 1);
  ui.click(button("Undo"));
  expect(ui.visible(button("Pitch"))).toBe(true);
  expect(ui.visible(button("Q4 budget"))).toBe(true);
});
