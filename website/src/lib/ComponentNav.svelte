<script>
  import { families } from './catalog.js';

  let { current = '' } = $props();
  let sidebar = $state();

  function revealSelection(container, slug) {
    if (!container?.clientHeight) return;
    const selected = container.querySelector('a[aria-current="page"]');
    if (!slug || !selected) {
      container.scrollTop = 0;
      return;
    }
    const link = selected.getBoundingClientRect();
    const viewport = container.getBoundingClientRect();
    if (link.top < viewport.top || link.bottom > viewport.bottom) {
      container.scrollTop += link.top - viewport.top - (viewport.height - link.height) / 2;
    }
  }

  $effect(() => revealSelection(sidebar, current));
</script>

{#snippet links()}
  <nav aria-label="Component navigation">
    <a href="/components/" aria-current={current ? undefined : 'page'} class="mb-3 block rounded-md px-2.5 py-1.5 text-sm font-semibold hover:bg-plate aria-[current=page]:bg-plate aria-[current=page]:text-action">Components</a>
    {#each families as family (family.slug)}
      <div class="mb-4">
        <p class="mb-1 px-2.5 text-xs font-semibold text-muted">{family.name}</p>
        <ul class="grid gap-px">
          {#each family.components as item (item.slug)}
            <li><a href={'/components/' + item.slug + '/'} aria-current={current === item.slug ? 'page' : undefined} class="block rounded-md px-2.5 py-1.5 text-sm hover:bg-plate aria-[current=page]:bg-plate aria-[current=page]:font-semibold aria-[current=page]:text-action">{item.name}</a></li>
          {/each}
        </ul>
      </div>
    {/each}
  </nav>
{/snippet}

<aside bind:this={sidebar} class="hidden border-r border-line pr-5 lg:sticky lg:top-9 lg:block lg:max-h-[calc(100dvh-4.5rem)] lg:self-start lg:overflow-y-auto">
  {@render links()}
</aside>
{#key current}
  <details class="group rounded-lg border border-line bg-white lg:hidden"
    ontoggle={({ currentTarget }) => revealSelection(currentTarget.querySelector('div'), current)}>
    <summary class="flex cursor-pointer list-none items-center justify-between gap-3 px-3.5 py-2.5 text-sm font-semibold"><span>Browse components</span><span aria-hidden="true" class="text-muted group-open:rotate-180">⌄</span></summary>
    <div class="max-h-[55dvh] overflow-y-auto border-t border-line p-2">
      {@render links()}
    </div>
  </details>
{/key}
