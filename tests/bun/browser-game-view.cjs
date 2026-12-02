// Exercise real DOM input against the Gallery module already built by the media suite.
module.exports = async function gameView(page, base) {
  const url = new URL(base);
  url.searchParams.set("component", "game-view");
  await page.goto(url.href);
  await page.waitForFunction(() => window.plico?.semantics().some(n => n.label === "Flight deck"));
  const [left, top, right, bottom] = await page.evaluate(() =>
    window.plico.semantics().find(n => n.label === "Flight deck").bounds
  );
  await page.mouse.click((left + right) / 2, (top + bottom) / 2);
  await page.waitForFunction(() => window.plico.semantics().some(n => n.label === "Position +0 · Shots 1"));
  await page.keyboard.down("d");
  try {
    await page.waitForFunction(() => window.plico.semantics().some(n => /^Position \+[1-9]\d* · Shots 1$/.test(n.label)));
  } finally {
    await page.keyboard.up("d");
  }
  await page.keyboard.press("Space");
  await page.waitForFunction(() => window.plico.semantics().some(n => /^Position \+[1-9]\d* · Shots 2$/.test(n.label)));
  console.log("Gallery GameView: canvas pointer and physical keyboard reach the running simulation");
};
