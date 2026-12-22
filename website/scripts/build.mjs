import { createHash } from 'node:crypto';
import { cp, mkdir, readFile, rename, stat, writeFile } from 'node:fs/promises';
import { basename, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = new URL('../', import.meta.url);
const repo = fileURLToPath(new URL('../', root));
const gallery = resolve(repo, process.env.CARGO_TARGET_DIR || 'target', 'plico-web-host');

async function run(cmd, cwd) {
  const child = Bun.spawn(cmd, { cwd, stdout: 'inherit', stderr: 'inherit' });
  const status = await child.exited;
  if (status !== 0) process.exit(status);
}

await run(['bash', 'crates/plico-web-host/web/build.sh'], repo);

const bundles = ['pkg', 'previews', 'pkg-gl', 'previews-gl'];
const bindings = 'plico_web_host.js';
const wasmName = 'plico_web_host_bg.wasm';
const galleryFiles = ['index.html', 'main.js', 'preview-runtime.js', ...bundles.flatMap((dir) => [
  `${dir}/${bindings}`, `${dir}/${wasmName}`,
])];

for (const file of galleryFiles) {
  const asset = await stat(`${gallery}/${file}`);
  if (!asset.isFile() || asset.size === 0) throw new Error(`Invalid Gallery asset: ${file}`);
  if (asset.size > 25 * 1024 * 1024) throw new Error(`Gallery asset exceeds the Workers limit: ${file}`);
}

await run(['bun', 'run', 'vite', 'build'], fileURLToPath(root));

const output = new URL('dist/gallery/', root);
await cp(gallery, output, {
  recursive: true,
  filter: (source) => basename(source) !== 'component-source',
});

for (const bundle of bundles) {
  const directory = new URL(`${bundle}/`, output);
  const wasm = new URL(wasmName, directory);
  const runtime = new URL('runtime/', directory);
  const hash = createHash('sha256').update(await readFile(wasm)).digest('hex').slice(0, 20);
  const filename = `plico_web_host_bg.${hash}.wasm`;
  const entry = new URL(bindings, directory);
  const js = await readFile(entry, 'utf8');
  const original = `new URL('${wasmName}', import.meta.url)`;
  if (!js.includes(original)) throw new Error(`Could not locate the WASM URL in ${bundle} bindings`);
  await mkdir(runtime);
  await rename(wasm, new URL(filename, runtime));
  await writeFile(entry, js.replaceAll(original, `new URL('runtime/${filename}', import.meta.url)`));
}
