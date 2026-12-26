<script>
  import Layers from '../lib/Layers.svelte';
  import { components } from '../lib/catalog.js';
  import { release } from '../lib/release.js';
  const picks = ['switch', 'slider', 'tabs', 'liquid-glass'].map(slug => components.find(item => item.slug === slug));
</script>

<svelte:head>
  <title>Plico · A Rust GUI framework</title>
  <meta name="description" content="Build native and web interfaces in Rust with Plico. Explore the framework, try interactive components and copy working examples.">
</svelte:head>

<main class="overflow-hidden">
  <section class="wrap-site grid items-center pt-14 lg:grid-cols-[.94fr_1.06fr] lg:py-9">
    <div class="relative z-10">
      <a class="group inline-flex items-center gap-2.5 text-sm font-medium text-action hover:text-action-hover" href="/components/nova/">
        <span class="rounded-md bg-plate px-2 py-1 font-mono text-xs">{release}</span>
        Try Nova controls <span aria-hidden="true" class="motion-safe:transition-transform group-hover:translate-x-1">→</span>
      </a>
      <h1 class="mt-6 text-[clamp(2.4rem,5.9vw,5.1rem)] leading-[1.04] font-[650] tracking-[-0.07em]">Native apps.<br><span class="text-action">Written in Rust.</span></h1>
      <p class="mt-6 max-w-[38ch] text-lg leading-relaxed tracking-tight text-muted sm:text-xl">Plico is a GPU-rendered GUI framework for desktop and web. Write your views as Rust functions and keep state in ordinary structs.</p>
      <div class="mt-8 flex flex-wrap gap-2 text-sm font-semibold">
        <a class="inline-flex items-center gap-3 rounded-[10px] bg-action px-3.5 py-3 sm:px-5 sm:py-3.5 text-white shadow-md shadow-blue-600/20 hover:bg-action-hover" href="/docs/">Get started <span aria-hidden="true">→</span></a>
        <a class="rounded-[10px] border border-line bg-white px-3.5 py-3 sm:px-5 sm:py-3.5 shadow-xs hover:border-action hover:text-action" href="/components/">Components</a>
      </div>
    </div>
    <div class="relative mx-auto w-full max-w-145 lg:mx-0 lg:max-w-none">
      <div class="absolute -inset-20 -z-10 bg-[radial-gradient(ellipse,#dbeaff,transparent_68%)]"></div>
      <Layers />
    </div>
  </section>

  <section class="wrap-site border-t border-line py-12">
    <div class="mb-6 flex items-baseline justify-between gap-4">
      <h2 class="text-xl font-semibold tracking-[-0.05em] sm:text-4xl">Component library</h2>
      <a href="/components/" class="shrink-0 text-sm font-medium text-action hover:underline">View all {components.length} →</a>
    </div>
    <div class="grid grid-cols-2 gap-4 lg:grid-cols-4">
      {#each picks as item}
        <a href={'/components/' + item.slug + '/'} class="group overflow-hidden rounded-2xl border border-line hover:border-action/50">
          <div class="grid h-32 place-items-center bg-slate-50 sm:h-40">
            {#if item.slug === 'switch'}
              <div class="flex gap-3" aria-hidden="true">
                {#each ['bg-slate-300','bg-action'] as bg,i}
                  <div class={'flex h-7 w-12 items-center rounded-full p-1 '+bg}><div class="size-5 rounded-full bg-white shadow-sm motion-safe:transition-transform {i ? 'translate-x-5 group-hover:translate-x-0' : 'group-hover:translate-x-5'}"></div></div>
                {/each}
              </div>
            {:else if item.slug === 'slider'}
              <div class="h-1.5 w-3/5 rounded-full bg-slate-200"><div class="relative h-full w-3/5 rounded-full bg-action motion-safe:transition-all group-hover:w-4/5"><i class="absolute -top-2 -right-3 size-[22px] rounded-full border-4 border-action bg-white shadow-md"></i></div></div>
            {:else if item.slug === 'tabs'}
              <div class="flex rounded-xl border border-line bg-slate-100 p-1 text-[11px] font-medium text-muted shadow-xs sm:text-sm">
                <span class="rounded-lg bg-white px-2 py-1.5 text-ink shadow-sm sm:px-4">Day</span><span class="p-1.5 sm:px-3">Week</span><span class="p-1.5 sm:px-3">Year</span>
              </div>
            {:else}
              <div class="relative isolate grid size-full place-items-center overflow-hidden bg-blue-100">
                <div class="absolute -z-10 h-24 w-56 -rotate-45 rounded-full bg-linear-to-r from-cyan-300 via-blue-500 to-indigo-400 motion-safe:transition-transform group-hover:-rotate-30"></div>
                <div class="h-14 w-28 rounded-full border border-white/80 bg-white/30 shadow-lg inset-shadow-sm inset-shadow-white/70 backdrop-blur-md"></div>
              </div>
            {/if}
          </div>
          <div class="flex justify-between border-t border-line p-4 text-sm font-semibold group-hover:text-action">{item.name}<span aria-hidden="true">↗</span></div>
        </a>
      {/each}
    </div>
  </section>
  <section class="wrap-site grid gap-8 border-t border-line py-12 md:grid-cols-3">
    {#each [['Build a component','Borrow props, keep local state and return a typed action.','/docs/components/'],['Desktop services','Choose which dialogs, notifications and background tasks your app needs.','/docs/desktop/'],['Web rendering','Run the same views in a browser with WebGPU or WebGL2.','/docs/web/']] as [title, detail, href]}
      <a {href} class="group"><h2 class="text-xl font-semibold tracking-tight group-hover:text-action">{title} →</h2><p class="mt-2 text-muted">{detail}</p></a>
    {/each}
  </section>
</main>
