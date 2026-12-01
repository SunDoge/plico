import { test } from "bun:test";
import { join } from "node:path";
import { buildBrowserWasm, chromePath } from "./browser-wasm";
import { commandTimeout, runCommand } from "./process";

test("Gallery video controls present decoded frames on the WebGL canvas", async () => {
  const bindings = await buildBrowserWasm(
    ["-p", "plico-web-host", "--features", "component-previews"],
    "plico_web_host.wasm", "browser-gallery-previews",
  );
  const host = "crates/plico-web-host/web";
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const path = new URL(request.url).pathname;
      // Serve the production host and its generated modules, including JS snippets.
      const file = path.startsWith("/previews/")
        ? Bun.file(join(bindings, path.slice("/previews/".length)))
        : Bun.file(join(host, path === "/" ? "index.html" : path));
      return await file.exists() ? new Response(file) : new Response(null, { status: 404 });
    },
  });
  try {
    const chrome = chromePath();
    await runCommand([
      "node", "crates/plico-video/web/gallery-smoke.cjs", server.url.href, ...(chrome ? [chrome] : []),
    ], 120_000);
  } finally {
    server.stop(true);
  }
}, commandTimeout + 245_000);
