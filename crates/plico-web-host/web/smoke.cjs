// npm install --prefix /tmp/plico-web-host-qa playwright
// NODE_PATH=/tmp/plico-web-host-qa/node_modules node crates/plico-web-host/web/smoke.cjs
const assert = require("node:assert/strict");
const { chromium } = require("playwright");
(async () => {
  const browser = await chromium.launch({
    headless: true,
    ...(process.env.CHROMIUM_PATH ? {executablePath:process.env.CHROMIUM_PATH} : {}),
    args: ["--no-sandbox", "--enable-unsafe-swiftshader", "--use-angle=swiftshader"],
  });
  try {
    for (const scale of [1, 2]) {
      const context = await browser.newContext({viewport:{width:1120,height:820},deviceScaleFactor:scale});
      const page = await context.newPage();
      const errors = [];
      page.on("pageerror", e => errors.push(String(e)));
      await page.goto(process.env.PLICO_WEB_URL || "http://127.0.0.1:8080");
      await page.waitForFunction(() => window.plico?.state || !document.querySelector("#error").hidden);
      async function healthy() {
        assert.equal(await page.locator("#error").textContent(), "");
        assert.deepEqual(errors, []);
      }
      async function click(label) {
        const node = await page.evaluate(label => window.plico.semantics().find(n => n.label === label && !n.disabled), label);
        assert.ok(node, label);
        const [x0,y0,x1,y1] = node.bounds;
        await page.mouse.click((x0+x1)/2, (y0+y1)/2);
      }
      await healthy();
      await click("Liquid Glass Showcase");
      await page.waitForFunction(() => window.plico.state.router.current === "LiquidGlassShowcase");
      await healthy();
      await click("Component kit");
      await page.waitForFunction(() => window.plico.state.router.current === "ComponentKit");
      await click("Clear filters");
      await page.waitForFunction(() => window.plico.state.component_kit.cleared);
      await healthy();
      await click("Controls");
      await page.waitForFunction(() => window.plico.state.router.current === "Controls");
      for (let i=0;i<3;i++) await click("Increment");
      await page.waitForFunction(() => window.plico.state.count === 3);
      await click("Dark theme");
      await page.waitForFunction(() => window.plico.state.dark);
      await click("Data table");
      await page.waitForFunction(() => window.plico.state.router.current === "DataTable");
      await click("Filter projects");
      const inputValue = value => page.waitForFunction(value =>
        window.plico.semantics().some(n=>n.label==="Filter projects" && n.value===value), value);
      await page.waitForFunction(()=>document.activeElement?.matches('input[aria-label="Text input"]'));
      const initialTop = await page.evaluate(() => {
        const top = document.activeElement.getBoundingClientRect().top;
        const spacer = document.createElement("div");
        spacer.id = "scroll-fixture";
        spacer.style.height = "200px";
        document.body.append(spacer);
        document.body.scrollTop = 60;
        return top;
      });
      await page.waitForFunction(top => document.body.scrollTop === 60 &&
        document.activeElement.getBoundingClientRect().top === top - 60, initialTop);
      await page.evaluate(() => document.querySelector("#scroll-fixture").remove());
      await page.waitForFunction(top => document.activeElement.getBoundingClientRect().top === top, initialTop);
      const ime = await context.newCDPSession(page);
      const compose = text => ime.send("Input.imeSetComposition", {
        text, selectionStart:text.length, selectionEnd:text.length,
      });
      await compose("ni");
      await inputValue("");
      await compose("你好");
      await ime.send("Input.insertText", {text:"你好"});
      await inputValue("你好");
      await compose("hao");
      await compose("");
      await inputValue("你好");
      await ime.detach();
      await page.keyboard.press("Control+a");
      await page.keyboard.type("Plico");
      await inputValue("Plico");
      await page.waitForFunction(() => window.plico.semantics().some(n => n.label === "Clear filter"));
      // Seed a DOM paste with mixed Unicode, then use Chromium's own cut/copy/paste events.
      const payload = "漫画 · 第２卷 📚";
      await page.keyboard.press("Control+a");
      assert.equal(await page.locator("canvas").evaluate((canvas,text)=>{
        const data=new DataTransfer();
        data.setData("text/plain",text);
        return canvas.dispatchEvent(new ClipboardEvent("paste",{clipboardData:data,cancelable:true,bubbles:true}));
      },payload),false);
      await inputValue(payload);
      await page.keyboard.press("Control+a");
      assert.equal(await page.locator("canvas").evaluate(canvas=>{
        const data=new DataTransfer();
        data.setData("text/html","<b>rich text</b>");
        return canvas.dispatchEvent(new ClipboardEvent("paste",{clipboardData:data,cancelable:true,bubbles:true}));
      }),true);
      await inputValue(payload);
      await page.keyboard.press("Control+x");
      await inputValue("");
      await page.keyboard.press("Control+v");
      await inputValue(payload);
      await page.keyboard.press("Control+a");
      await page.keyboard.press("Control+c");
      await page.keyboard.press("End");
      await page.keyboard.press("Control+v");
      await inputValue(payload+payload);
      await click("Clear filter");
      await healthy();
      // The experiments section sits below the fold of the sidebar.
      const listPoint=await page.evaluate(()=>window.plico.semantics().find(n=>n.label==="Data table").bounds);
      // DOM line deltas have a CSS distance independent of devicePixelRatio.
      await page.evaluate(([x, y]) => document.querySelector("canvas").dispatchEvent(
        new WheelEvent("wheel", {clientX:x+40, clientY:y+10, deltaMode:1, deltaY:2, cancelable:true})
      ), listPoint);
      await page.waitForFunction(y => Math.abs(
        window.plico.semantics().find(n=>n.label==="Data table").bounds[1] - (y-32)
      ) < 0.1, listPoint[1]);
      await page.emulateMedia({reducedMotion:"reduce"});
      // Allow the media-query change listener to run before the next notch.
      await page.evaluate(() => new Promise(resolve => requestAnimationFrame(resolve)));
      const firstMoved = await page.evaluate(async ([x,y]) => {
        const top = () => window.plico.semantics().find(n => n.label === "Data table").bounds[1];
        const start = top();
        document.querySelector("canvas").dispatchEvent(new WheelEvent("wheel", {
          clientX:x+40, clientY:y, deltaMode:1, deltaY:-1, cancelable:true,
        }));
        for (let i=0; i<20; i++) {
          await new Promise(resolve => requestAnimationFrame(resolve));
          if (top() !== start) return top()-start;
        }
      }, listPoint);
      assert.ok(Math.abs(firstMoved-16)<0.1, "reduced-motion wheel should move one full line immediately");
      await page.emulateMedia({reducedMotion:"no-preference"});
      await page.mouse.move(listPoint[0]+40,listPoint[1]+10);
      await page.mouse.wheel(0,600);
      await page.waitForFunction(()=>window.plico.semantics().find(n=>n.label==="2048").bounds[3]<innerHeight-90);
      await page.waitForFunction(() => window.plico.nextFrameDelay === undefined);
      await click("2048");
      await page.waitForFunction(() => window.plico.state.router.current === "Game2048");
      await page.keyboard.press("ArrowLeft");
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("ArrowRight");
      await page.waitForFunction(() => window.plico.state.game2048.tiles.length > 2);
      await page.mouse.wheel(0,-600);
      await page.waitForFunction(()=>window.plico.semantics().find(n=>n.label==="Layout").bounds[1]>50);
      await page.waitForFunction(() => window.plico.nextFrameDelay === undefined);
      await click("Lists");
      await page.waitForFunction(() => window.plico.state.router.current === "Lists");
      const row = await page.evaluate(() => window.plico.semantics().find(n => n.label === "Record 00001"));
      assert.ok(row, "first virtual row");
      await page.mouse.move(row.bounds[0]+30, row.bounds[1]+12);
      await page.mouse.wheel(0, 720);
      await page.waitForFunction(() => {
        const labels=window.plico.semantics().map(n=>n.label).filter(s=>s?.startsWith("Record "));
        return labels.length && !labels.includes("Record 00001");
      });
      await page.mouse.move(listPoint[0]+40,listPoint[1]+10);
      await page.mouse.wheel(0,600);
      await page.waitForFunction(()=>window.plico.semantics().find(n=>n.label==="Motion").bounds[3]<innerHeight-90);
      await page.waitForFunction(() => window.plico.nextFrameDelay === undefined);
      await click("Motion");
      await page.waitForFunction(() => window.plico.state.router.current === "Motion");
      await healthy();
      await click("Pause shader");
      await page.mouse.move(listPoint[0]+40,listPoint[1]+10);
      await page.mouse.wheel(0,-600);
      await page.waitForFunction(()=>window.plico.semantics().find(n=>n.label==="Layout").bounds[1]>50);
      await page.waitForFunction(() => window.plico.nextFrameDelay === undefined);
      await click("Layout");
      await page.waitForFunction(() => window.plico.state.router.current === "Layout");
      const mainX = await page.evaluate(() => window.plico.semantics().find(n=>n.label === "The remaining space").bounds[0]);
      await click("Animate layout");
      await page.waitForFunction(x => {
        const main=window.plico.semantics().find(n=>n.label === "The remaining space");
        return window.plico.state.expanded && main.bounds[0] > x+59;
      }, mainX);
      await page.setViewportSize({width:760,height:740});
      await page.waitForFunction(scale => document.querySelector("canvas").width===760*scale, scale);
      await healthy();
      await page.setViewportSize({width:1120,height:820});
      await page.waitForFunction(scale => document.querySelector("canvas").width===1120*scale, scale);
      await click("Animate layout");
      await page.waitForFunction(() => !window.plico.state.expanded);
      await healthy();
      const backend = await page.evaluate(() => window.plico.backend);
      if (backend === "webgl2") {
        await click("Glass");
        await page.waitForFunction(() => window.plico.state.router.current === "Glass");
        await click("Move background");
        await page.waitForTimeout(500); // let checkbox feedback settle, then compare a fixed panel
        await healthy();
        const glass = await page.screenshot({clip:{x:230,y:340,width:300,height:190}});
        await click("Blur background");
        await page.waitForTimeout(300);
        await healthy();
        const clear = await page.screenshot({clip:{x:230,y:340,width:300,height:190}});
        assert.ok(!glass.equals(clear), "WebGL backdrop blur changes panel pixels");
      }
      await click("Controls");
      await page.waitForFunction(() => window.plico.state.router.current === "Controls");
      await page.setViewportSize({width:900,height:700});
      await page.waitForFunction(scale => {
        const c=document.querySelector("canvas");
        return c.width===900*scale && c.height===700*scale;
      }, scale);
      // Let transitions settle, then prove the host stops scheduling frames.
      // Hover feedback and the delayed scrollbar fade have separate deadlines.
      await page.waitForFunction(()=>window.plico.nextFrameDelay===undefined);
      const frames=await page.evaluate(()=>window.plico.frames);
      await page.waitForTimeout(200);
      assert.equal(await page.evaluate(()=>window.plico.frames), frames, "idle rAF");
      await page.evaluate(() => {
        for (let i=0;i<100;i++) window.dispatchEvent(new Event("plico-wake"));
      });
      await page.waitForFunction(before => window.plico.frames > before, frames);
      await page.waitForTimeout(200);
      assert.equal(await page.evaluate(()=>window.plico.frames), frames+1, "wake burst rAF");
      await healthy();
      console.log(JSON.stringify({scale,backend,frames,page:"Controls",counter:3,checks:["pointer","theme","text-input","ime","clipboard","keyboard2048","virtual-scroll","wgsl-effects",...(backend === "webgl2" ? ["backdrop-blur"] : []),"grid-layout","resize","idle"]}));
      const preview = new URL(page.url());
      preview.searchParams.set("component", "button");
      await page.goto(preview.href);
      await page.waitForFunction(() => window.plico?.frames > 0 || document.querySelector("#error")?.hidden === false);
      await healthy();
      assert.equal(await page.evaluate(() => window.plico.semantics().some(n => n.label === "Navigation")), false);
      const moveOver = async label => {
        const bounds = await page.evaluate(label =>
          window.plico.semantics().find(node => node.label === label).bounds, label);
        await page.mouse.move((bounds[0] + bounds[2]) / 2, (bounds[1] + bounds[3]) / 2);
      };
      await moveOver("Add one");
      await page.waitForFunction(() => getComputedStyle(document.querySelector("canvas")).cursor === "pointer");
      await page.mouse.move(1, 1);
      await page.waitForFunction(() => getComputedStyle(document.querySelector("canvas")).cursor === "default");
      await click("Add one");
      await page.waitForFunction(() => window.plico.semantics().some(n => n.label === "Count: 1"));
      preview.searchParams.set("component", "checkbox-group");
      await page.goto(preview.href);
      const checked = (header, mail, calendar) => page.waitForFunction(states => {
        if (!window.plico?.frames) return false;
        const nodes = window.plico.semantics();
        return ["Notifications", "Mail", "Calendar"].every((label, index) =>
          nodes.some(node => node.role === "CheckBox" && node.label === label && node.checked === states[index])
        );
      }, [header, mail, calendar]);
      await checked("mixed", "true", "false");
      const header = await page.evaluate(() => window.plico.semantics()
        .find(node => node.role === "CheckBox" && node.label === "Notifications").bounds);
      // The center of the indicator changes from a dash to a check mark.
      // Crop in CSS coordinates so this also checks the DPR transform.
      const indicator = async () => {
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        return page.screenshot({clip:{
          x: Math.round(header[0] + 3),
          y: Math.round((header[1] + header[3]) / 2 - 5),
          width: 10, height: 10,
        }});
      };
      const mixedIndicator = await indicator();
      await page.mouse.click((header[0] + header[2]) / 2, (header[1] + header[3]) / 2);
      await checked("true", "true", "true");
      assert.ok(!mixedIndicator.equals(await indicator()), `checkbox mark updates at DPR ${scale}`);
      await page.keyboard.press("Space");
      await checked("false", "false", "false");
      await healthy();
      preview.searchParams.set("component", "alert-dialog");
      await page.goto(preview.href);
      await page.waitForFunction(() => window.plico?.frames > 0);
      await click("Archive project");
      await page.waitForFunction(() => window.plico.semantics().some(node =>
        node.role === "AlertDialog" && node.label === "Archive project?"
      ));
      await page.keyboard.press("Escape");
      await page.waitForFunction(() => window.plico.semantics().some(node => node.label === "No response") &&
        !window.plico.semantics().some(node => node.role === "AlertDialog")
      );
      await click("Archive project");
      await page.waitForFunction(() => window.plico.semantics().some(node => node.role === "AlertDialog"));
      await page.keyboard.press("Enter");
      await page.waitForFunction(() => window.plico.semantics().some(node => node.label === "Archived"));
      await healthy();
      const hasLabel = label => page.waitForFunction(label =>
        window.plico?.frames && window.plico.semantics().some(node => node.label === label), label
      );
      preview.searchParams.set("component", "alert--activity-log");
      await page.goto(preview.href);
      await hasLabel("Upload activity");
      await click("Report upload failure");
      await page.waitForFunction(() => window.plico.semantics().some(node =>
        node.role === "Alert" && node.label === "Upload failed Retry the upload."
      ));
      await click("Complete upload");
      await hasLabel("Upload 1 complete");
      assert.equal(await page.evaluate(() => window.plico.semantics().some(node => node.role === "Alert")), false);
      await healthy();
      preview.searchParams.set("component", "progress--activity");
      await page.goto(preview.href);
      await hasLabel("Primary activity");
      const firstActivityFrame = await page.evaluate(() => window.plico.frames);
      await page.waitForFunction(frame => window.plico.frames >= frame + 3, firstActivityFrame);
      await click("Show second spinner");
      await hasLabel("Secondary activity");
      await page.emulateMedia({ reducedMotion: "reduce" });
      await page.waitForFunction(() => window.plico.nextFrameDelay == null);
      await page.emulateMedia({ reducedMotion: "no-preference" });
      await page.waitForFunction(() => window.plico.nextFrameDelay != null);
      await healthy();
      preview.searchParams.set("component", "scroll--visibility");
      await page.goto(preview.href);
      await hasLabel("Within 32 px · yes");
      await hasLabel("In view · no");
      // Drive the DOM wheel path with CSS-space deltas. Headless Chromium's
      // CDP mouse wheel normalizes its synthetic delta by device scale.
      const scrollPreview = async (label, deltaX, deltaY) => {
        const handled = await page.evaluate(({label, deltaX, deltaY}) => {
          const canvas = document.querySelector("canvas");
          const rect = canvas.getBoundingClientRect();
          const [left, top, right, bottom] = window.plico.semantics()
            .find(node => node.label === label).bounds;
          const event = new WheelEvent("wheel", {
            clientX: rect.left + (left + right) / 2,
            clientY: rect.top + (top + bottom) / 2,
            deltaX, deltaY, cancelable: true,
          });
          Object.defineProperty(event, "wheelDeltaY", { value: -120 });
          canvas.dispatchEvent(event);
          return event.defaultPrevented;
        }, {label, deltaX, deltaY});
        assert.equal(handled, true);
      };
      await scrollPreview("Scroll viewport", 0, 104);
      await hasLabel("Fully visible · yes");
      await scrollPreview("Scroll viewport", 0, 120);
      await hasLabel("In view · no");
      preview.searchParams.set("component", "scroll--focus-ring");
      await page.goto(preview.href);
      await hasLabel("Commands");
      await page.locator("canvas").focus();
      for (let i = 0; i < 5; i++) await page.keyboard.press("Tab");
      await page.waitForFunction(() => {
        const nodes = window.plico.semantics();
        const commands = nodes.find(node => node.label === "Commands");
        const rename = nodes.find(node => node.label === "Rename");
        return commands && rename && Math.abs(commands.bounds[3] - rename.bounds[3] - 5) < 1;
      });
      await healthy();
      preview.searchParams.set("component", "scroll");
      await page.goto(preview.href);
      await hasLabel("Horizontal cards");
      const cardLeft = await page.evaluate(() => window.plico.semantics()
        .find(node => node.label === "Card 2").bounds[0]);
      await scrollPreview("Horizontal cards", 53, 0);
      await page.waitForFunction(left => Math.abs(window.plico.semantics()
        .find(node => node.label === "Card 2").bounds[0] - left + 53) < 1, cardLeft);
      await healthy();
      preview.searchParams.set("component", "virtual-list");
      await page.goto(preview.href);
      await hasLabel("Build 1");
      const rowTop = await page.evaluate(() => window.plico.semantics()
        .find(node => node.label === "Build 1").bounds[1]);
      await scrollPreview("Build 1", 0, 570);
      await page.waitForFunction(top => {
        const nodes = window.plico.semantics();
        return !nodes.some(node => node.label === "Build 1") && nodes.some(node =>
          node.label === "Build 20" && Math.abs(node.bounds[1] - top) < 1
        );
      }, rowTop);
      await healthy();
      await require("./wheel-smoke.cjs")(page, preview.href);
      await healthy();
      preview.searchParams.set("component", "decimal-input");
      await page.goto(preview.href);
      await page.waitForFunction(() => window.plico?.frames > 0 || document.querySelector("#error")?.hidden === false);
      await healthy();
      await click("Increase Amount");
      await page.waitForFunction(() => window.plico.semantics().some(n => n.label === "Amount" && n.value === "12.51"));
      await click("Amount");
      await page.waitForFunction(() => document.activeElement?.matches('input[aria-label="Text input"]'));
      await page.keyboard.press("ArrowUp");
      await page.waitForFunction(() => window.plico.semantics().some(n => n.label === "Amount" && n.value === "12.52"));
      await healthy();
      preview.searchParams.set("component", "text-input");
      await page.goto(preview.href);
      await page.waitForFunction(() => window.plico?.frames > 0 || document.querySelector("#error")?.hidden === false);
      await healthy();
      await moveOver("Project name");
      await page.waitForFunction(() => getComputedStyle(document.querySelector("canvas")).cursor === "text");
      await click("Project name");
      await page.waitForFunction(() => document.activeElement?.matches('input[aria-label="Text input"]'));
      const projectValue = value => page.waitForFunction(value =>
        window.plico.semantics().some(n => n.label === "Project name" && n.value === value), value);
      await page.keyboard.press("Control+a");
      await page.keyboard.insertText("שלום");
      await projectValue("שלום");
      await page.keyboard.press("Home");
      await page.keyboard.press("ArrowLeft");
      await page.keyboard.press("Shift+ArrowLeft");
      await page.keyboard.insertText("X");
      await projectValue("שXום");
      await healthy();
      preview.searchParams.set("component", "video");
      await page.goto(preview.href);
      await page.waitForFunction(() => window.plico?.frames >= 4 || document.querySelector("#error")?.hidden === false);
      await healthy();
      await click("Pause");
      await page.waitForFunction(() => window.plico.semantics().some(n => n.label === "Play"));
      await healthy();
      await context.close();
    }
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode=1; });
