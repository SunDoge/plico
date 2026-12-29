<script>
  import { untrack } from 'svelte';

  let { component, fullSize = false, dark = $bindable(false) } = $props();
  const height = $derived(fullSize ? '620px' : component.tallPreview ? '440px' : '280px');
  let frame = $state();
  let attempt = $state(0);
  let status = $state('loading');
  let renderer = $state('');
  const url = $derived('/gallery/?component=' + component.slug + (dark ? '&theme=dark' : ''));

  function toggleTheme() {
    dark = !dark;
    frame.contentWindow.plico.setPreviewDark(dark);
  }

  function restart() {
    status = 'loading';
    attempt += 1;
  }

  $effect(() => {
    const preview = frame;
    if (!preview) return;
    const slowAfter = Date.now() + 12_000;
    const timer = window.setInterval(() => {
      const runtime = preview.contentWindow?.plico;
      const error = preview.contentDocument?.querySelector('#error');
      if (error && !error.hidden) {
        status = 'error';
      } else if (runtime?.frames > 0) {
        renderer = runtime.backend === 'webgpu' ? 'WebGPU' : 'WebGL2';
        status = 'ready';
      } else {
        if (Date.now() >= slowAfter) status = 'slow';
        return;
      }
      window.clearInterval(timer);
    }, 100);
    return () => window.clearInterval(timer);
  });
</script>

<div class="overflow-hidden rounded-xl border border-line bg-white">
  <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-2 gap-y-1 px-3 py-1.5 text-xs sm:px-4" class:border-b={__HAS_GALLERY__} class:border-line={__HAS_GALLERY__}>
    <div role="status" class="flex items-center gap-2 font-medium text-muted">
      <span aria-hidden="true" class="size-1.5 rounded-full {status === 'ready' ? 'bg-emerald-600' : 'bg-action/40'}"></span>
      {#if !__HAS_GALLERY__}Live preview unavailable in this build
      {:else if status === 'ready'}
        <span class="hidden sm:inline">Interactive preview</span>
        <span class="font-mono sm:ml-1 sm:border-l sm:border-line sm:pl-3">{renderer}</span>
      {:else if status === 'error'}Preview could not load
      {:else if status === 'slow'}Still loading preview…
      {:else}Loading preview…{/if}
    </div>
    {#if __HAS_GALLERY__}
      <div class="flex items-center gap-1 text-muted [&_button]:cursor-pointer [&_button]:rounded-md [&_button]:p-1.5 [&_button:hover]:text-action [&_button:hover]:bg-plate [&_button:focus-visible]:outline-2 [&_button:focus-visible]:outline-action">
        {#if status === 'error' || status === 'slow'}
          <button type="button" onclick={restart} class="font-semibold text-action">Retry</button>
        {:else if status === 'ready'}
          <button type="button" aria-label="Dark preview" aria-pressed={dark} title={dark ? 'Use light theme' : 'Use dark theme'} onclick={toggleTheme} class="aria-pressed:bg-plate aria-pressed:text-action">
            <svg class="size-4" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none" aria-hidden="true">
              {#if dark}
                <circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/>
              {:else}
                <path d="M20.8 13A9 9 0 0 1 11 3a9 9 0 1 0 9.8 10Z"/>
              {/if}
            </svg>
          </button>
          <button type="button" aria-label="Reset preview" title="Reset preview" onclick={restart}>
            <svg class="size-4" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none" aria-hidden="true">
              <path d="M3 11a9 9 0 1 1 2.5 7M3 4v7h7"/>
            </svg>
          </button>
        {/if}
        <a href={url} target="_blank" rel="noopener external" class="ml-1 border-l border-line pl-3 font-semibold hover:text-action">Open Gallery <span aria-hidden="true">↗</span></a>
      </div>
    {/if}
  </div>
  {#if __HAS_GALLERY__}
    <div aria-busy={status === 'loading' || status === 'slow'} class="relative overflow-hidden bg-[#f7f8fa] [--preview-scale:1] {fullSize
        ? 'sm:bg-[radial-gradient(ellipse_at_0%_0%,#88b7d4,transparent_58%),radial-gradient(ellipse_at_100%_10%,#9ec9c5,transparent_63%),linear-gradient(145deg,#254365,#54748b)] sm:px-6 sm:py-7 lg:px-10 lg:py-8'
        : 'min-[360px]:[--preview-scale:1.08] sm:[--preview-scale:1.24] lg:[--preview-scale:1.45]'}" style:--preview-height={height}>
      <div class="relative h-[calc(var(--preview-height)*var(--preview-scale))] overflow-hidden {fullSize ? 'sm:rounded-xl sm:shadow-2xl sm:shadow-slate-950/35' : ''}">
        {#key attempt}
          <!-- Theme changes go to the running Tree. Only a new example or Reset should reload it. -->
          <iframe bind:this={frame} src={untrack(() => url)} title={component.name + ' interactive preview'} inert={status !== 'ready'} class="absolute top-0 left-0 block h-[var(--preview-height)] w-[calc(100%/var(--preview-scale))] origin-top-left border-0 [transform:scale(var(--preview-scale))]" class:opacity-0={status !== 'ready'}></iframe>
        {/key}
      </div>
      {#if status === 'loading' || status === 'slow'}
        <div aria-hidden="true" class="pointer-events-none absolute inset-0 grid place-items-center">
          <span class="size-5 rounded-full border-2 border-line border-t-action motion-safe:animate-spin"></span>
        </div>
      {/if}
    </div>
  {/if}
</div>
