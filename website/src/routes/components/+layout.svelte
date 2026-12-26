<script>
  import { page } from '$app/state';
  import ComponentNav from '../../lib/ComponentNav.svelte';

  let { children } = $props();
</script>

<main class="wrap-site grid gap-7 py-5 lg:grid-cols-[12rem_minmax(0,1fr)] lg:gap-9 lg:py-9">
  <ComponentNav current={page.params.slug?.split('--')[0]} />
  <div class="min-w-0">
    {@render children()}
  </div>
</main>
