import { readFile, readdir } from 'node:fs/promises';

export async function readComponentExamples(directory) {
  const files = await readdir(directory, { withFileTypes: true });
  const examples = await Promise.all(files
    .filter((file) => file.isFile() && file.name.endsWith('.rs'))
    .sort((a, b) => a.name.localeCompare(b.name))
    .map(async ({ name: file }) => {
      const stem = file.slice(0, -3);
      const parts = stem.split('__');
      if (parts.length > 2 || !parts.every((part) => /^[a-z][a-z0-9]*(?:_[a-z][a-z0-9]*)*$/.test(part))) {
        throw new Error(`Gallery preview must use component.rs or component__variant.rs: ${file}`);
      }
      const [slug, variant] = parts.map((part) => part.replaceAll('_', '-'));
      const words = parts.at(-1).split('_');
      const source = await readFile(new URL(file, directory), 'utf8');
      const header = source.match(/^(?:\/\/!.*(?:\r?\n|$))+/)?.[0] ?? '';
      return {
        slug: variant ? `${slug}--${variant}` : slug,
        variantOf: variant ? slug : undefined,
        name: header.match(/^\/\/![ \t]+@name[ \t]+(.+)/m)?.[1].trim()
          ?? words.map((word) => word[0].toUpperCase() + word.slice(1)).join(' '),
        description: header.match(/^\/\/![ \t]+([^@\s].*)/m)?.[1],
        family: header.match(/^\/\/![ \t]+@family[ \t]+([A-Za-z][A-Za-z ]*)/m)?.[1].trim(),
        tallPreview: /^\/\/![ \t]+@tall[ \t]*$/m.test(header),
        source: source.slice(header.length).trim(),
      };
    }));
  if (!examples.length) throw new Error(`No Gallery examples found in ${directory}`);
  const sources = Object.fromEntries(examples.map(({ slug, source }) => [slug, source]));
  const components = new Map(examples
    .filter(({ variantOf }) => !variantOf)
    .map(({ source, variantOf, ...example }) => [example.slug, { ...example, variants: [] }]));
  for (const { source, variantOf, ...example } of examples) {
    if (!variantOf) continue;
    const component = components.get(variantOf);
    if (!component) throw new Error(`Gallery variant ${example.slug} has no default preview`);
    component.variants.push(example);
  }
  return { components: [...components.values()], sources };
}
