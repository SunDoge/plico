<script>
  import { page } from '$app/state';
  import ComponentNav from '../../lib/ComponentNav.svelte';

  let { children } = $props();
</script>

<main class="mx-auto grid w-[calc(100%-2rem)] max-w-320 gap-7 py-5 sm:w-[calc(100%-4rem)] lg:grid-cols-[12rem_minmax(0,1fr)] lg:gap-9 lg:py-9">
  <ComponentNav current={page.params.slug} />
  <div class="min-w-0">
    {@render children()}
  </div>
</main>
