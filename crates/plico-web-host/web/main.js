import { initPreviewRuntime } from "./preview-runtime.js";
import { mountEmbeddedDocument } from "./embedded-document.js";
import { bindTextInput } from "./text-input.js";
import { frameScheduler } from "./frames.js";
import { bindCanvasInput } from "./input.js";

const canvas = document.querySelector("canvas");
const error = document.querySelector("#error");
let app, editor, embeddedDocument, failed = false;
function fail(e) {
  failed = true;
  error.hidden = false;
  error.textContent = String(e?.stack ?? e);
  console.error(e);
}
const schedule = frameScheduler(time => {
  if (failed) return;
  try {
    const rect = canvas.getBoundingClientRect();
    const pending = app.frame(time, Math.max(1, Math.floor(rect.width)),
      Math.max(1, Math.floor(rect.height)), devicePixelRatio);
    editor.sync(rect);
    embeddedDocument?.(app, rect);
    window.plico.frames++;
    window.plico.nextFrameDelay = pending ? app.next_frame_delay_ms() : undefined;
    return window.plico.nextFrameDelay;
  } catch (e) { fail(e); }
});
function invoke(fn) { try { fn(); schedule(); } catch(e) { fail(e); } }
try {
  const params = new URL(location.href).searchParams;
  const component = params.get("component");
  const { default: init, Gallery, runtimeAsset } = await (component
    ? import("./previews/plico_web_host.js")
    : import("./pkg/plico_web_host.js"));
  if (runtimeAsset) await initPreviewRuntime(init, runtimeAsset);
  else await init();
  window.addEventListener("plico-wake", schedule);
  const renderer = params.get("renderer") || "auto";
  await document.fonts.ready;
  app = await Gallery.create_wgpu(canvas, renderer, component ?? undefined);
  window.plico = { backend: app.renderer_name(), frames: 0,
    get state() { return this.frames ? JSON.parse(app.debug_state()) : null; },
    semantics: () => JSON.parse(app.semantics()), schedule };
  if (component === "web-view") embeddedDocument = mountEmbeddedDocument();
  editor = bindTextInput(canvas, app, invoke);
  bindCanvasInput(canvas, app, invoke, editor);
  for (const target of [canvas, editor.element]) {
    for (const type of ["keydown", "keyup"]) target.addEventListener(type, e => invoke(() => {
      if (e.isComposing || e.keyCode === 229) return;
      if (app.key(performance.now(), e)) e.preventDefault();
      editor.sync();
    }));
  }
  canvas.addEventListener("contextmenu", e => e.preventDefault());
  new ResizeObserver(schedule).observe(canvas);
  window.addEventListener("resize", schedule);
  schedule();
} catch(e) { fail(e); }
