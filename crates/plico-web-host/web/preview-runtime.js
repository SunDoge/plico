const CACHE = "plico-component-runtime";

export async function initPreviewRuntime(init, asset) {
  // Only the website's content-addressed bundle can be reused after a rebuild.
  if (!asset.pathname.includes("/runtime/")) return init();

  const cache = await globalThis.caches?.open(CACHE).catch(() => null);
  if (!cache) return init();

  const cached = await cache.match(asset.href).catch(() => null);
  if (cached) {
    try {
      return await init({ module_or_path: cached });
    } catch {
      await cache.delete(asset.href).catch(() => {});
    }
  }

  const response = await fetch(asset);
  if (!response.ok) throw new Error(`Preview runtime returned HTTP ${response.status}`);

  const store = cache.put(asset.href, response.clone()).catch(() => {});
  try {
    const runtime = await init({ module_or_path: response });
    await store;
    // Keep the current revision and its immediate predecessor during rollouts.
    const keys = await cache.keys().catch(() => []);
    const previous = keys.filter(({ url }) => url !== asset.href).slice(0, -1);
    await Promise.allSettled(previous.map((key) => cache.delete(key)));
    return runtime;
  } catch (error) {
    await store;
    await cache.delete(asset.href).catch(() => {});
    throw error;
  }
}
