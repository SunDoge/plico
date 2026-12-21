<script>
  import { families, systemMonitor } from '../lib/catalog.js';
</script>

<svelte:head>
  <meta name="description" content="Explore the controls, layouts and rendering features of Plico, a Rust GUI framework.">
  <title>Plico · Rust GUI components</title>
</svelte:head>

<main class="mx-auto w-[calc(100%-2rem)] max-w-320 sm:w-[calc(100%-4rem)]">
  <section class="grid items-center gap-10 py-14 lg:grid-cols-[0.86fr_1.12fr] lg:gap-16 lg:py-28" aria-labelledby="title">
    <div>
      <p class="mb-4 flex items-center gap-2 font-mono text-xs font-semibold tracking-widest text-action">
        <span aria-hidden="true" class="size-2 rotate-45 bg-[#8272d1]"></span>RUST GUI FRAMEWORK
      </p>
      <h1 id="title" class="text-[clamp(3rem,5.35vw,5.35rem)] leading-none font-bold tracking-[-0.065em]">Build interfaces<br>in plain Rust.</h1>
      <p class="mt-5 max-w-[34ch] text-lg leading-relaxed text-muted">Compose a dialog, wire a table or animate a view with the same Plico components that power the gallery.</p>
      <div class="mt-7 flex flex-wrap gap-2.5">
        <a class="rounded-lg bg-action px-3.5 py-2.5 text-sm font-semibold text-white hover:bg-action-hover" href="/components/">Browse components <span aria-hidden="true">↗</span></a>
        {#if __HAS_GALLERY__}
          <a class="rounded-lg border border-line bg-white px-3.5 py-2.5 text-sm font-semibold hover:border-action hover:text-action" href="/gallery/" rel="external">Run the gallery <span aria-hidden="true">↗</span></a>
          {#if systemMonitor}
            <a class="rounded-lg border border-line bg-white px-3.5 py-2.5 text-sm font-semibold hover:border-action hover:text-action" href="/showcase/">Try the system monitor <span aria-hidden="true">↗</span></a>
          {/if}
        {/if}
      </div>
    </div>
    <figure class="overflow-hidden rounded-2xl border border-line bg-white shadow-xl shadow-action/10">
      <figcaption class="grid min-h-9 grid-cols-[1fr_auto_1fr] items-center gap-3 bg-plate px-3 text-xs text-muted">
        <span class="flex gap-1" aria-hidden="true"><i class="size-1.5 rounded-full bg-muted/50"></i><i class="size-1.5 rounded-full bg-muted/50"></i><i class="size-1.5 rounded-full bg-muted/50"></i></span>
        Plico Gallery
        <span class="hidden justify-self-end font-mono text-[10px] font-semibold tracking-wider text-action sm:block">COMPONENT KIT</span>
      </figcaption>
      <img src="/assets/component-kit.png" alt="Plico Gallery showing feedback controls, pagination and the scroll edge example." width="1280" height="850" fetchpriority="high" class="block h-auto w-full">
    </figure>
  </section>

  <section class="border-t border-line pt-8 pb-16" id="components" aria-labelledby="catalog-title">
    <h2 id="catalog-title" class="mb-5 text-3xl font-bold tracking-tight">Components</h2>
    <div class="grid grid-cols-2 gap-3 lg:grid-cols-5">
      {#each families as family (family.slug)}
        <a class="group relative rounded-xl border border-line bg-white p-4 hover:border-action/45 hover:bg-plate/30" href={'/components/#' + family.slug}>
          <h3 class="pr-4 text-lg font-bold tracking-tight">{family.name}</h3>
          <p class="mt-2 text-sm text-muted">{family.description}</p>
          <span class="absolute top-3 right-3 text-action" aria-hidden="true">↗</span>
        </a>
      {/each}
    </div>
  </section>
</main>
