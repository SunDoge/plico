<script>
  import ComponentExample from '../../lib/ComponentExample.svelte';

  import { systemMonitor } from '../../lib/catalog.js';
</script>

<svelte:head>
  <title>System monitor · Plico</title>
  <meta name="description" content="Inspect simulated processes and a live CPU chart in an interactive demo rendered by Plico.">
</svelte:head>

<main class="mx-auto w-[calc(100%-1.5rem)] max-w-300 pt-7 pb-14 sm:w-[calc(100%-4rem)] sm:pt-9">
  <header class="mb-5 px-1">
    <h1 class="text-3xl font-bold tracking-tight sm:text-4xl">System monitor</h1>
    <p class="mt-2 max-w-xl text-base leading-relaxed text-muted">
      Explore live system activity with Plico.
    </p>
  </header>
  {#if systemMonitor}
    <ComponentExample component={systemMonitor} fullSize />
  {:else}
    <p role="status" class="rounded-xl border border-line bg-white p-4 text-sm text-muted">Live demo unavailable in this build.</p>
  {/if}
</main>
