<script>
  import ComponentCode from '../../../lib/ComponentCode.svelte';
  let { data } = $props();
  const next = $derived(data.guides[data.index + 1]);
</script>

<svelte:head>
  <title>{data.title} · Plico docs</title>
  <meta name="description" content={data.intro}>
</svelte:head>

<main class="wrap-site grid items-start gap-8 py-8 lg:grid-cols-[13rem_minmax(0,1fr)] lg:py-12 xl:grid-cols-[13rem_minmax(0,1fr)_12rem] xl:gap-14">
  <nav aria-label="Guides" class="border-b border-line pb-5 lg:sticky lg:top-10 lg:border-0">
    <p class="eyebrow mb-4 lg:pl-3">Documentation</p>
    <div class="flex flex-wrap gap-1 text-sm lg:grid">
      {#each data.guides as guide,i}
        <a href={guide.href} aria-current={data.index === i ? 'page' : undefined} class="rounded-lg px-3 py-2 text-muted hover:text-action aria-[current=page]:bg-plate aria-[current=page]:font-medium aria-[current=page]:text-action">{guide.title}</a>
      {/each}
    </div>
  </nav>
  <article class="min-w-0">
    <h1 class="text-4xl font-semibold tracking-[-0.05em] sm:text-5xl">{data.title}</h1>
    <p class="mt-4 text-lg leading-relaxed text-muted">{data.intro}</p>
    {#each data.sections as section (section.id)}
      <section id={section.id} class="mt-10 scroll-mt-8">
        <h2 class="text-2xl font-semibold tracking-tight">{section.title}</h2>
        <p class="my-3 leading-7 break-words text-muted">{section.text}</p>
        {#if section.code}
          <ComponentCode label={section.label ?? section.language ?? 'Rust'} code={section.code} html={section.html}/>
        {/if}
        {#if section.link}
          <a class="mt-3 inline-block text-sm font-medium text-action hover:underline" href={section.link[0]}>{section.link[1]} →</a>
        {/if}
      </section>
    {/each}
    <div class="mt-12 border-t border-line py-6 text-right">
      <a class="font-medium text-action hover:underline" href={next?.href ?? '/components/'}>{next?.title ?? 'Component library'} →</a>
    </div>
  </article>
  <nav aria-label="On this page" class="sticky top-10 hidden gap-3 border-l border-line pl-5 text-sm xl:grid">
    <p class="font-semibold">On this page</p>
    {#each data.sections as section}
      <a href={'#' + section.id} class="text-muted hover:text-action">{section.title}</a>
    {/each}
  </nav>
</main>
