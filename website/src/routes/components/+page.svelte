<script>
  import { families } from '../../lib/catalog.js';

  let query = $state('');
  const terms = $derived(query.trim().toLowerCase().split(/\s+/).filter(Boolean));
  const matching = $derived(families.map((family) => ({
    ...family,
    components: family.components.filter((item) => {
      const searchable = [family.name, item.name, item.description, item.platform].join(' ').toLowerCase();
      return terms.every((term) => searchable.includes(term));
    }),
  })).filter(({ components }) => components.length));
  const count = $derived(matching.reduce((sum, family) => sum + family.components.length, 0));
</script>

<svelte:head><title>Components · Plico</title></svelte:head>

<div>
  <h1 class="text-4xl font-bold tracking-tight sm:text-5xl">Components</h1>
  <p class="mt-3 text-base text-muted">Browse the component library, try live examples and copy the Rust code.</p>
  <div class="mt-6 max-w-sm">
    <label for="component-search" class="sr-only">Find a component</label>
    <input id="component-search" type="search" bind:value={query} placeholder="Find a component…" class="w-full rounded-lg border border-line bg-white px-3.5 py-2.5 text-sm placeholder:text-muted focus-visible:outline-2 focus-visible:outline-action">
  </div>
  <p role="status" class="mt-2 text-sm text-muted" class:sr-only={!terms.length}>
    {count === 0 ? 'No components match your search.' : `${count} ${count === 1 ? 'component' : 'components'}`}
  </p>
  {#each matching as family (family.slug)}
    <section id={family.slug} class="mt-9 scroll-mt-5">
      <h2 class="mb-3 text-xl font-bold tracking-tight">{family.name}</h2>
      <div class="grid gap-3 sm:grid-cols-2">
        {#each family.components as item (item.slug)}
          <a class="relative rounded-xl border border-line bg-white p-4 hover:border-action/45 hover:bg-plate/30" href={'/components/' + item.slug + '/'}>
            <h3 class="pr-5 font-semibold">{item.name}</h3>
            {#if item.platform === 'desktop'}<span class="text-xs font-medium text-action">Desktop only</span>{/if}
            {#if item.description}<p class="mt-1 text-sm text-muted">{item.description}</p>{/if}
            <span aria-hidden="true" class="absolute top-4 right-4 text-action">↗</span>
          </a>
        {/each}
      </div>
    </section>
  {/each}
</div>
