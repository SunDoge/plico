import { initPreviewRuntime } from "./preview-runtime.js";
import { bindTextInput } from "./text-input.js";
import { frameScheduler } from "./frames.js";
import { bindCanvasInput } from "./input.js";

let canvas = document.querySelector("canvas");
const error = document.querySelector("#error");
let app, editor, failed = false;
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
    const frame = window.frameElement;
    const previewScale = frame?.offsetWidth
      ? frame.getBoundingClientRect().width / frame.offsetWidth
      : 1;
    const pending = app.frame(time, Math.max(1, Math.floor(rect.width)),
      Math.max(1, Math.floor(rect.height)), devicePixelRatio * previewScale);
    editor.sync(rect);
    window.plico.frames++;
    window.plico.nextFrameDelay = pending ? app.next_frame_delay_ms() : undefined;
    return window.plico.nextFrameDelay;
  } catch (e) { fail(e); }
});
function invoke(fn) { try { fn(); schedule(); } catch(e) { fail(e); } }
try {
  const params = new URL(location.href).searchParams;
  const component = params.get("component");
  const renderer = params.get("renderer") || "auto";
  const bundle = component ? "previews" : "pkg";
  async function create(backend) {
    const dir = backend === "webgpu" ? bundle : bundle + "-gl";
    const { default: init, Gallery, runtimeAsset } = await import(`./${dir}/plico_web_host.js`);
    if (runtimeAsset) await initPreviewRuntime(init, runtimeAsset);
    else await init();
    await document.fonts.ready;
    return Gallery.create_wgpu(canvas, backend, component ?? undefined);
  }

  const auto = renderer === "auto";
  const gpu = auto ? await navigator.gpu?.requestAdapter().catch(() => null)
    : renderer === "webgpu";
  try {
    app = await create(auto ? (gpu ? "webgpu" : "webgl") : renderer);
  } catch (e) {
    if (!auto || !gpu) throw e;
    // A canvas that acquired a WebGPU context cannot switch to WebGL2.
    const fresh = canvas.cloneNode(false);
    canvas.replaceWith(fresh);
    canvas = fresh;
    app = await create("webgl");
  }
  window.addEventListener("plico-wake", schedule);
  if (component && params.get("theme") === "dark") app.set_preview_dark(true);
  window.plico = { backend: app.renderer_name(), frames: 0,
    get state() { return this.frames ? JSON.parse(app.debug_state()) : null; },
    setPreviewDark: dark => invoke(() => app.set_preview_dark(dark)),
    semantics: () => JSON.parse(app.semantics()), schedule };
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
