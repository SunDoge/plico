<script>
  import { components, examplesFor, families } from '../../lib/catalog.js';

  const total = components.flatMap(examplesFor).length;
  const searchable = value => value.toLowerCase().replaceAll(/[_-]/g, ' ');

  let query = $state('');
  const terms = $derived(searchable(query).split(/\s+/).filter(Boolean));
  const matching = $derived(families.map((family) => ({
    ...family,
    components: family.components.filter((item) => {
      const index = searchable([family.name, item.slug, item.name, item.description, item.platform,
        ...examplesFor(item).map(variant => variant.name)].join(' '));
      return terms.every(term => index.includes(term));
    }),
  })).filter(({ components }) => components.length));
  const count = $derived(matching.reduce((sum, family) => sum + family.components.length, 0));
</script>

<svelte:head><title>Components · Plico</title></svelte:head>

<div>
  <h1 class="text-4xl font-bold tracking-tight sm:text-5xl">Components</h1>
  <p class="mt-3 text-base text-muted">Browse {components.length} components and {total} live Rust examples. Try a variant in light or dark mode and copy its code.</p>
  <div class="mt-6 max-w-md">
    <label for="component-search" class="sr-only">Find a component</label>
    <input id="component-search" type="search" bind:value={query} placeholder="Find a component or variant…" class="w-full rounded-lg border border-line bg-white px-3.5 py-2.5 text-sm placeholder:text-muted focus-visible:outline-2 focus-visible:outline-action">
  </div>
  <p role="status" class="mt-2 text-sm text-muted" class:sr-only={!terms.length}>
    {count === 0 ? 'No components match your search.' : `${count} ${count === 1 ? 'component' : 'components'}`}
  </p>
  {#each matching as family (family.slug)}
    <section id={family.slug} class="mt-9 scroll-mt-5">
      <h2 class="mb-3 text-xl font-semibold tracking-tight">{family.name} <span class="ml-1 font-mono text-xs text-muted">{family.components.length}</span></h2>
      <div class="divide-y divide-line border-y border-line">
        {#each family.components as item (item.slug)}
          <div class="group relative grid items-baseline gap-1 py-4 pr-8 hover:bg-plate/35 md:grid-cols-[minmax(10rem,30%)_1fr]">
            <h3 class="text-sm font-semibold">
              <a class="after:absolute after:inset-0 group-hover:text-action" href={'/components/' + item.slug + '/'}>{item.name}</a>
              {#if item.platform === 'desktop'}<span class="ml-1 text-xs font-medium text-action">Desktop only</span>{/if}
            </h3>
            <div>
              {#if item.description}<p class="text-sm text-muted">{item.description}</p>{/if}
              {#if item.variants?.length}
                <div class="mt-2 flex flex-wrap gap-1.5">
                  {#each item.variants as variant (variant.slug)}
                    <a href={'/components/' + variant.slug + '/'} class="relative rounded-md bg-plate px-2 py-1 text-xs font-medium text-action hover:underline">{variant.name}</a>
                  {/each}
                </div>
              {/if}
            </div>
            <span aria-hidden="true" class="absolute top-4 right-2 text-muted group-hover:text-action">→</span>
          </div>
        {/each}
      </div>
    </section>
  {/each}
</div>
