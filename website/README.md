# Plico website

[plico.naiwa.dev](https://plico.naiwa.dev/) is a SvelteKit site served by Cloudflare Workers Static Assets. The source was imported from SunDoge/plico-website at `a4b3d70` with the local system monitor showcase. This checkout contains everything needed to edit the site and build the Gallery.

## Development

Run these commands from the Plico repository root. Anvix installs the website's dependencies using Bun and the frozen [website lockfile](bun.lock). Editing the site does not require a WASM build.

```sh
anvix run //website:dev
```

The site reads [Gallery previews](../apps/gallery/src/component_preview/) directly. Add `component.rs` for a component or `component__variant.rs` for a variant. Restart the dev server after changing Rust examples. Use [catalog.js](src/lib/catalog.js) for additional descriptions, grouping and API notes.

Each variant has its own URL. For example, `nova__dialog.rs` builds at `/components/nova--dialog/`. The example's leading `//!` lines can set `@name`, `@family`, `@tall` and a description. The browser renders the same example whose source appears on the page. Switching themes preserves its state. Reset starts a new preview.

The native quickstart and release links use [release.js](src/lib/release.js). Update that tag after a release. The Gallery and guide snippets follow the current checkout.

## Interactive build

Install the [Web Gallery prerequisites](../docs/web.md#运行-gallery) including the wasm32 target and the wasm-bindgen CLI version in Cargo.lock. The build script accepts `WASM_BINDGEN`, a matching mise installation, or the CLI on PATH.

```sh
anvix build //website:build
anvix run //website:preview -- 8080
```

Anvix runs `//website:gallery` for the WebAssembly bundles and `//website:pages` for the static SvelteKit pages. The final `//website:build` step checks the asset sizes, copies the Gallery into `dist/` and fingerprints the WASM files.

Preview serves `website/dist/` at http://127.0.0.1:8080/ using Python 3. The build invokes the [Web Gallery build](../crates/plico-web-host/web/build.sh) from this checkout. Cargo handles incremental compilation. Component pages and the [system monitor](src/routes/showcase/) use the smaller preview bundle. The full Gallery loads separately at `/gallery/`. Each has a WebGPU build and a WebGL2 fallback, all with content-hashed WASM URLs. Previews skip Parley’s optional word-break dictionaries. Use the full Gallery for dictionary-sensitive text checks. The guides under `/docs/` pull examples directly from this checkout.

Run `mise run test:gallery` and `mise run test:browser-gallery` from the repository root to check Gallery interactions and the browser host.

## Deployment

With an authenticated Cloudflare CLI (`cf`), run `anvix run //website:deploy` from the repository root. This builds the site and publishes it to the existing `plico-website` Worker using [cloudflare.config.ts](cloudflare.config.ts). To inspect the build without publishing, run `cd website && cf deploy dist --dry-run` after building.
