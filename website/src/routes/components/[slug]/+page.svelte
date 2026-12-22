<script>
  import ComponentCode from '../../../lib/ComponentCode.svelte';
  import ComponentExample from '../../../lib/ComponentExample.svelte';

  let { data } = $props();
  const component = $derived(data.component);
  let selection = $state(null);
  const active = $derived(component.variants.find(({ slug }) => slug === selection) ?? component);
  const sections = $derived([
    ...(component.platform === 'desktop' ? [] : [['example', 'Example']]),
    ...(active.imports ? [['import', 'Import']] : []),
    ['usage', 'Usage'],
    ...(component.api?.length ? [['api', 'API reference']] : []),
  ]);
</script>

<svelte:head>
  <title>{component.name} · Plico components</title>
  <meta name="description" content={component.description}>
</svelte:head>

<div class="grid items-start gap-9 xl:grid-cols-[minmax(0,1fr)_10rem] xl:gap-10">
  <article class="min-w-0">
    <nav aria-label="Breadcrumb" class="flex flex-wrap items-center gap-2 text-xs text-muted">
      <a href="/components/" class="hover:text-action">Components</a>
      <span aria-hidden="true">/</span>
      <a href={'/components/#' + component.family.slug} class="hover:text-action">{component.family.name}</a>
    </nav>
    <h1 class="mt-3 text-4xl font-semibold tracking-[-0.05em] sm:text-5xl">{component.name}</h1>
    {#if component.platform === 'desktop'}
      <span class="mt-3 inline-flex rounded-md bg-plate px-2 py-1 text-xs font-medium text-action">Desktop only</span>
    {/if}
    {#if component.description}
      <p class="mt-3 max-w-prose text-base leading-relaxed text-muted">{component.description}</p>
    {/if}

    <nav aria-label="On this page" class="mt-5 flex flex-wrap gap-x-4 gap-y-2 border-y border-line py-2.5 text-sm text-muted xl:hidden">
      {#each sections as [id, label] (id)}
        <a href={'#' + id} class="hover:text-action">{label}</a>
      {/each}
    </nav>

    <div class="mt-8 grid grid-cols-1 gap-9">
      {#if component.platform !== 'desktop'}
        <section id="example" aria-labelledby="example-heading" class="scroll-mt-5">
          <h2 id="example-heading" class="mb-3 text-xl font-semibold tracking-tight">Example</h2>
          {#if component.variants.length}
            <fieldset class="mb-3 flex flex-wrap gap-2">
              <legend class="sr-only">Example variant</legend>
              {#each [{ slug: component.slug, name: 'Default' }, ...component.variants] as variant (variant.slug)}
                <label class="relative cursor-pointer">
                  <input class="peer sr-only" type="radio" name="preview-variant" value={variant.slug} checked={active.slug === variant.slug} onchange={() => { selection = variant.slug; }}>
                  <span class="block rounded-lg border border-line bg-white px-3 py-1.5 text-sm font-medium text-muted hover:text-action peer-checked:border-action/40 peer-checked:bg-plate peer-checked:text-action peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-action">{variant.name}</span>
                </label>
              {/each}
            </fieldset>
          {/if}
          {#key active.slug}
            <ComponentExample component={{ slug: active.slug, name: component.name, tallPreview: active.tallPreview || component.tallPreview }} />
          {/key}
        </section>
      {/if}

      {#key active.slug}
        {#if active.imports}
          <section id="import" aria-labelledby="import-heading" class="scroll-mt-5">
            <h2 id="import-heading" class="mb-3 text-xl font-semibold tracking-tight">Import</h2>
            <ComponentCode code={active.imports} html={active.importHtml} />
          </section>
        {/if}

        <section id="usage" aria-labelledby="usage-heading" class="scroll-mt-5">
          <h2 id="usage-heading" class="mb-3 text-xl font-semibold tracking-tight">Usage</h2>
          {#if active.slug !== component.slug && active.description}
            <p class="mb-4 max-w-prose text-sm leading-relaxed text-muted">{active.description}</p>
          {:else if component.usage}
            <p class="mb-4 max-w-prose text-sm leading-relaxed text-muted">{component.usage}</p>
          {/if}
          {#if active.code}
            <ComponentCode code={active.code} html={active.codeHtml} label="Rust example" />
          {/if}
          {#if component.source}
            <a href={component.source} class="text-sm font-semibold text-action hover:underline">View desktop example <span aria-hidden="true">↗</span></a>
          {/if}
        </section>
      {/key}

      {#if component.api?.length}
        <section id="api" aria-labelledby="api-heading" class="scroll-mt-5">
          <h2 id="api-heading" class="text-xl font-semibold tracking-tight">API reference</h2>
          <dl class="mt-3 divide-y divide-line border-y border-line">
            {#each component.api as [name, description] (name)}
              <div class="grid items-baseline gap-x-4 gap-y-1 py-3 text-sm sm:grid-cols-[minmax(0,12rem)_1fr]">
                <dt><code class="inline-block max-w-full rounded bg-plate px-1.5 py-0.5 font-mono text-xs break-all text-action">{name}</code></dt>
                <dd class="leading-relaxed text-muted">{description}</dd>
              </div>
            {/each}
          </dl>
        </section>
      {/if}
    </div>

    <nav aria-label="Component pages" class="mt-9 flex flex-wrap justify-between gap-3 border-t border-line py-4 text-sm font-semibold text-action">
      {#if data.previous}<a href={'/components/' + data.previous.slug + '/'} class="hover:underline">← {data.previous.name}</a>{/if}
      {#if data.next}<a href={'/components/' + data.next.slug + '/'} class="ml-auto hover:underline">{data.next.name} →</a>{/if}
    </nav>
  </article>

  <aside class="sticky top-9 hidden xl:block">
    <nav aria-label="On this page" class="border-l border-line pl-4">
      <p class="mb-2 text-xs font-semibold text-ink">On this page</p>
      <ul class="grid gap-2 text-sm text-muted">
        {#each sections as [id, label] (id)}
          <li><a href={'#' + id} class="hover:text-action">{label}</a></li>
        {/each}
      </ul>
    </nav>
  </aside>
</div>
