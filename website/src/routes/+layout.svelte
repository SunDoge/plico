<script>
  import '../lib/site.css';

  let { children } = $props();
</script>

<svelte:head>
  <link rel="icon" href="/assets/plico.svg" type="image/svg+xml">
</svelte:head>

<div class="min-h-screen bg-paper font-sans text-ink [&_a:focus-visible]:outline-2 [&_a:focus-visible]:outline-offset-4 [&_a:focus-visible]:outline-action">
  <header class="mx-auto flex min-h-18 w-[calc(100%-2rem)] max-w-320 flex-wrap items-center justify-between gap-4 border-b border-line sm:w-[calc(100%-4rem)]">
    <a class="flex items-center gap-2 text-xl font-bold tracking-tight" href="/" aria-label="Plico home">
      <img src="/assets/plico.svg" alt="" width="27" height="27">
      Plico
    </a>
    <nav aria-label="Main navigation" class="flex items-center gap-5 text-sm sm:gap-7">
      <a href="/components/" class="hover:text-action">Components</a>
      <a href="https://github.com/SunDoge/plico" class="hover:text-action">GitHub <span aria-hidden="true">↗</span></a>
    </nav>
  </header>
  {@render children()}
  <footer class="mx-auto flex min-h-18 w-[calc(100%-2rem)] max-w-320 items-center justify-between gap-4 border-t border-line text-sm text-muted sm:w-[calc(100%-4rem)]">
    <span>Plico</span>
    <a href="https://github.com/SunDoge/plico" class="hover:text-action">Source on GitHub <span aria-hidden="true">↗</span></a>
  </footer>
</div>
