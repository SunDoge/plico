import { error } from '@sveltejs/kit';
import { highlight } from '../../../lib/highlight.server.js';
import { components, families } from '../../../lib/catalog.js';

export function entries() {
  return components.flatMap(component =>
    [component, ...(component.variants ?? [])].map(({ slug }) => ({ slug })));
}

function exampleSource({ slug, name, description, tallPreview, platform }) {
  const code = platform === 'desktop' ? null : __COMPONENT_SOURCE__[slug];
  if (!code && platform !== 'desktop') error(500, 'Missing component source');
  const imports = code?.match(/^(?:use\s+[^;]+;\n?)+/m)?.[0].trimEnd() ?? '';
  return { slug, name, description, tallPreview, code, imports, codeHtml: code ? highlight(code) : null, importHtml: highlight(imports) };
}

export function load({ params }) {
  const [base] = params.slug.split('--');
  const index = components.findIndex(({ slug }) => slug === base);
  if (index < 0) error(404, 'Component not found');
  const component = components[index];
  const active = params.slug === base ? component : component.variants?.find(v => v.slug === params.slug);
  if (!active) error(404, 'Example not found');
  const family = families.find(({ components: items }) => items.includes(component));
  return {
    active: exampleSource(active),
    component: {
      ...component,
      family: { name: family.name, slug: family.slug },
    },
    previous: components[index - 1],
    next: components[index + 1],
  };
}
