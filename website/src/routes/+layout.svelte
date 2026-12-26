<script>
  import '../lib/site.css';
  import { page } from '$app/state';
  import { repository as repo, release, releaseUrl } from '../lib/release.js';
  let { children } = $props();
  const links = [['Docs', '/docs/'], ['Components', '/components/'], ['Showcase', '/showcase/']];
</script>

<svelte:head>
  <link rel="icon" href="/assets/plico.svg" type="image/svg+xml">
</svelte:head>

<div class="min-h-screen bg-paper font-sans text-ink antialiased [&_a:focus-visible]:outline-2 [&_a:focus-visible]:outline-offset-4 [&_a:focus-visible]:outline-action">
  <header class="border-b border-line">
    <div class="wrap-site flex min-h-17 items-center gap-3 sm:gap-12">
      <a class="flex items-center gap-1 text-xl font-bold tracking-[-0.06em] sm:text-2xl" href="/" aria-label="Plico home">
        <img src="/assets/plico.svg" alt="" width="32" height="32" class="size-6 sm:size-8">Plico
      </a>
      <nav aria-label="Main navigation" class="ml-auto flex gap-3 text-xs font-medium text-muted sm:ml-0 sm:gap-7 sm:text-sm">
        {#each links as [title, href]}
          <a {href} aria-current={page.url.pathname.startsWith(href) ? 'location' : undefined} class="hover:text-action aria-current:text-action">{title}</a>
        {/each}
      </nav>
      <a href={repo} aria-label="Plico on GitHub" class="ml-auto hidden items-center gap-2 text-sm font-medium hover:text-action min-[410px]:flex">
        <svg viewBox="0 0 24 24" fill="currentColor" class="size-5" aria-hidden="true"><path d="M12 .6A11.7 11.7 0 0 0 8.3 23.4c.6.1.8-.3.8-.6v-2.3c-3.3.7-4-1.4-4-1.4-.5-1.3-1.3-1.7-1.3-1.7-1.1-.8.1-.8.1-.8 1.2.1 1.9 1.3 1.9 1.3 1 1.8 2.7 1.3 3.4 1 .1-.7.4-1.3.7-1.6-2.6-.3-5.4-1.3-5.4-5.8 0-1.3.5-2.4 1.2-3.2-.1-.3-.5-1.5.1-3.2 0 0 1-.3 3.3 1.2a11 11 0 0 1 6 0c2.3-1.5 3.3-1.2 3.3-1.2.6 1.7.2 2.9.1 3.2.8.8 1.2 1.9 1.2 3.2 0 4.5-2.8 5.5-5.4 5.8.4.4.8 1.1.8 2.2v3.3c0 .3.2.7.8.6A11.7 11.7 0 0 0 12 .6Z"/></svg>
        <span class="hidden sm:inline">GitHub ↗</span>
      </a>
    </div>
  </header>
  {@render children()}
  <footer class="wrap-site flex min-h-20 items-center justify-between gap-4 border-t border-line text-sm text-muted">
    <span class="flex items-center gap-2"><img src="/assets/plico.svg" alt="" width="21" height="21">Plico</span>
    <a href={releaseUrl} class="ml-auto hover:text-action">{release} release notes ↗</a>
    <a href={repo} class="hidden hover:text-action sm:block">Source on GitHub ↗</a>
  </footer>
</div>
