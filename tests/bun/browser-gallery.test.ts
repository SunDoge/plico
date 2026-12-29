import { test } from "bun:test";
import { join } from "node:path";
import { bindings, chromePath } from "./browser-wasm";

test("Gallery opens component previews and routes media and game input on the WebGL canvas", async () => {
  const modules = bindings("browser-gallery-previews");
  const host = "crates/plico-web-host/web";
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(request) {
      const path = new URL(request.url).pathname;
      // Serve the production host and its generated modules, including JS snippets.
      const modulePath = path.match(/^\/(?:pkg|previews)(?:-gl)?\/(.+)$/)?.[1];
      const file = modulePath
        ? Bun.file(join(modules, modulePath))
        : Bun.file(join(host, path === "/" ? "index.html" : path));
      return await file.exists() ? new Response(file) : new Response(null, { status: 404 });
    },
  });
  try {
    await require("./browser-gallery-smoke.cjs")(server.url.href, chromePath());
  } finally {
    server.stop(true);
  }
}, 120_000);
