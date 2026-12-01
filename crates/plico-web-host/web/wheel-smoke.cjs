// Browser wheel classification from MyGO internal/web/web_test.go, MIT, 2b2ff53d.
// Run against the actual WASM input binding in the mobile-zoom component preview.
const assert = require("node:assert/strict");

module.exports = async function checkWheelInput(page, base) {
  const url = new URL(base);
  url.searchParams.set("component", "mobile-zoom");
  await page.goto(url.href);
  const hasState = label => window.plico?.semantics().some(node => node.label === label);
  const waitState = label => page.waitForFunction(hasState, label);
  await waitState("Scale 1.00 · X 0.0 · Y 0.0");

  async function wheel({ ctrlKey = false, deltaMode = 0, deltaY, legacy = 0 }) {
    const canceled = await page.evaluate(({ ctrlKey, deltaMode, deltaY, legacy }) => {
      const canvas = document.querySelector("canvas");
      const rect = canvas.getBoundingClientRect();
      const photo = window.plico.semantics().find(node => node.label === "Shore photograph");
      const [left, top, right, bottom] = photo.bounds;
      const event = new WheelEvent("wheel", {
        clientX: rect.left + (left + right) / 2,
        clientY: rect.top + (top + bottom) / 2,
        ctrlKey, deltaMode, deltaY, cancelable: true,
      });
      Object.defineProperty(event, "wheelDeltaY", { value: legacy });
      canvas.dispatchEvent(event);
      return event.defaultPrevented;
    }, { ctrlKey, deltaMode, deltaY, legacy });
    assert.equal(canceled, true, "a consumed gesture cancels the DOM wheel event");
  }

  await wheel({ ctrlKey: true, deltaY: -100 * Math.log(2) });
  await waitState("Scale 2.00 · X 0.0 · Y 0.0");
  await wheel({ deltaY: 10 });
  await waitState("Scale 2.00 · X 0.0 · Y -10.0");
  await wheel({ ctrlKey: true, deltaY: -10, legacy: 120 });
  await waitState("Scale 2.00 · X 0.0 · Y 0.0");
  await wheel({ ctrlKey: true, deltaMode: 1, deltaY: 2 });
  await waitState("Scale 2.00 · X 0.0 · Y -32.0");
  await wheel({ ctrlKey: true, deltaMode: 2, deltaY: 1 });
  await waitState("Scale 2.00 · X 0.0 · Y -90.0");
};
