<script>
  import ComponentExample from '../../lib/ComponentExample.svelte';

  import { systemMonitor } from '../../lib/catalog.js';
</script>

<svelte:head>
  <title>System monitor · Plico</title>
  <meta name="description" content="Inspect simulated processes and a live CPU chart in an interactive demo rendered by Plico.">
</svelte:head>

<main class="wrap-site pt-7 pb-14 sm:pt-9">
  <header class="mb-5 px-1">
    <h1 class="text-3xl font-bold tracking-tight sm:text-4xl">System monitor</h1>
    <p class="mt-2 max-w-xl text-base leading-relaxed text-muted">
      Sort simulated processes and follow the CPU chart in a live Plico view.
    </p>
    {#if __HAS_GALLERY__}
      <a href="/gallery/" rel="external" class="mt-3 inline-block text-sm font-medium text-action hover:underline">Open the full Gallery ↗</a>
    {/if}
  </header>
  {#if systemMonitor}
    <ComponentExample component={systemMonitor} fullSize />
  {:else}
    <p role="status" class="rounded-xl border border-line bg-white p-4 text-sm text-muted">Live demo unavailable in this build.</p>
  {/if}
</main>
