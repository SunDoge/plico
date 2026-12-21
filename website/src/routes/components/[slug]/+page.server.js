import { error } from '@sveltejs/kit';
import highlighter from 'highlight.js/lib/core';
import rust from 'highlight.js/lib/languages/rust';
import { components, families } from '../../../lib/catalog.js';

highlighter.registerLanguage('rust', rust);
const highlight = (code) => highlighter.highlight(code, { language: 'rust' }).value;
export function entries() {
  return components.map(({ slug }) => ({ slug }));
}

function exampleSource(example) {
  const code = example.platform === 'desktop' ? null : __COMPONENT_SOURCE__[example.slug];
  if (!code && example.platform !== 'desktop') error(500, 'Missing component source');
  const imports = code?.match(/^(?:use\s+[^;]+;\n?)+/m)?.[0].trimEnd() ?? '';
  return { ...example, code, imports, codeHtml: code ? highlight(code.trimEnd()) : null, importHtml: highlight(imports) };
}

export function load({ params }) {
  const index = components.findIndex(({ slug }) => slug === params.slug);
  if (index < 0) error(404, 'Component not found');
  const component = components[index];
  const family = families.find(({ components: items }) => items.includes(component));
  return {
    component: {
      ...exampleSource(component),
      variants: (component.variants ?? []).map(exampleSource),
      family: { name: family.name, slug: family.slug },
    },
    previous: components[index - 1],
    next: components[index + 1],
  };
}
