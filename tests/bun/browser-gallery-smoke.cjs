// Run via mise run test:browser-gallery, or pass a running Gallery URL.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

async function smoke(address, chrome) {
  const browser = await chromium.launch({
    headless: true,
    executablePath: chrome || process.env.CHROMIUM_PATH,
    args: ["--no-sandbox", "--enable-unsafe-swiftshader", "--use-angle=swiftshader"],
  });
  try {
    const page = await browser.newPage({ viewport: { width: 850, height: 600 } });
    const errors = [];
    page.on("pageerror", e => errors.push(String(e)));
    // Observe the media clock independently of both the widget and its wake path.
    await page.addInitScript(() => {
      const create = document.createElement.bind(document);
      document.createElement = (...args) => {
        const node = create(...args);
        if (args[0] === "video") window.media = node;
        return node;
      };
    });
    const url = new URL(address || process.env.PLICO_WEB_URL || "http://127.0.0.1:8080");
    url.searchParams.set("renderer", "webgl");
    const find = label => page.evaluate(label => window.plico.semantics().find(n => n.label === label), label);
    async function click(label) {
      await page.waitForFunction(label => !document.querySelector("#error").hidden
        || window.plico?.semantics().some(n => n.label === label), label);
      assert.equal(await page.locator("#error").textContent(), "");
      const node = await find(label);
      assert.ok(node, label);
      const [x, y, right, bottom] = node.bounds;
      await page.mouse.click((x + right) / 2, (y + bottom) / 2);
    }
    await page.goto(url.href);
    await page.waitForFunction(() => window.plico?.semantics().some(n => n.label === "Component browser"));
    await click("Component browser");
    await page.waitForFunction(() => window.plico?.state?.page === "ComponentBrowser");
    await page.waitForFunction(() => window.plico?.semantics().some(n =>
      n.label === "Component browser" && n.value === "Loading indicators"));
    // Palette changes must keep the same retained controls and editor contents.
    url.searchParams.set("component", "nova");
    await page.goto(url.href);
    await click("Notifications");
    await click("Workspace name");
    await page.keyboard.press("End");
    await page.keyboard.type(" 2");
    await page.waitForFunction(() => window.plico.semantics().some(n =>
      n.label === "Workspace name" && n.value === "Design studio 2"));
    const field = await find("Workspace name");
    for (const dark of [true, false]) {
      const before = await page.evaluate(dark => {
        const frames = window.plico.frames;
        window.plico.setPreviewDark(dark);
        return frames;
      }, dark);
      await page.waitForFunction(before => window.plico.frames > before &&
        window.plico.semantics().some(n => n.label === "Workspace name"), before);
      assert.equal((await find("Workspace name")).id, field.id);
      assert.equal((await find("Workspace name")).value, field.value);
      assert.equal((await find("Notifications")).checked, "false");
    }
    url.searchParams.set("component", "video");
    await page.goto(url.href);
    await page.waitForFunction(() => !document.querySelector("#error").hidden
      || (window.media?.readyState >= 2
        && window.plico?.semantics().some(n => n.label === "Playback position")));
    assert.equal(await page.locator("#error").textContent(), "");
    async function rgb() {
      const img = await find("RGB film");
      assert.ok(img, "mounted system video");
      const [x,y,right,bottom] = img.bounds;
      const png = await page.screenshot({ clip: {
        x: Math.floor((x + right) / 2), y: Math.floor((y + bottom) / 2), width: 1, height: 1
      } });
      return page.evaluate(async bytes => {
        const pic = await createImageBitmap(new Blob([new Uint8Array(bytes)], {type:"image/png"}));
        const ctx = new OffscreenCanvas(1, 1).getContext("2d");
        ctx.drawImage(pic,0,0);
        const color = [...ctx.getImageData(0,0,1,1).data];
        pic.close();
        return color;
      }, [...png]);
    }
    if (await find("Pause")) await click("Pause");
    // Drive the slider with canvas input; the only signal delivering the new
    // paused image after the seek is the browser decoder notification.
    await click("Playback position");
    await page.keyboard.press("Home");
    async function waitColor(channel) {
      const deadline = Date.now() + 4000;
      do {
        const c = await rgb();
        if (c[channel] > 200 && c[(channel + 1) % 3] < 50 && c[(channel + 2) % 3] < 50) return;
      } while (Date.now() < deadline);
      throw Error("Gallery framebuffer did not show RGB channel " + channel + ": " + await rgb());
    }
    await waitColor(0);
    await page.keyboard.press("End");
    await waitColor(2);
    await page.keyboard.press("Home");
    await waitColor(0);
    await click("Play");
    await page.waitForFunction(() => !media.paused);
    if (!await page.evaluate(() => media.muted)) await click("Mute");
    await click("Show video");
    await page.waitForFunction(() => media.paused && !window.plico.semantics().some(n=>n.label==="RGB film"));
    await click("Show video");
    await page.waitForFunction(() => !media.paused && window.plico.semantics().some(n=>n.label==="RGB film"));
    await page.emulateMedia({reducedMotion:"reduce"});
    await page.waitForFunction(() => media.paused);
    await click("Mute");
    await page.waitForFunction(() => !media.muted && !media.paused);
    await click("Show video");
    await page.waitForFunction(() => !media.paused && !window.plico.semantics().some(n=>n.label==="RGB film"));
    await require("./browser-game-view.cjs")(page, url);
    assert.deepEqual(errors, []);
    console.log("Gallery system video: presented RGB pixels, seek, play, unmount, remount and reduced motion verified.");
  } finally { await browser.close(); }
}

module.exports = smoke;
if (require.main === module) {
  smoke(process.argv[2], process.argv[3]).catch(error => { console.error(error); process.exitCode = 1; });
}
