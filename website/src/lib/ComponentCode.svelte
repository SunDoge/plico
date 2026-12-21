<script>
  let { code, html, label = 'Rust' } = $props();
  let copyStatus = $state('');

  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      copyStatus = 'Copied';
    } catch {
      copyStatus = 'Select the code to copy it.';
    }
  }
</script>

<div class="overflow-hidden rounded-xl border border-line bg-[#fcfbfe]">
  <div class="flex min-h-10 flex-wrap items-center justify-between gap-2 border-b border-line px-3.5 text-xs text-muted">
    <span class="font-mono">{label}</span>
    <div class="flex items-center gap-2">
      <span role="status">{copyStatus}</span>
      <button type="button" onclick={copy} class="cursor-pointer rounded-md border border-transparent px-2 py-1 hover:border-line hover:bg-white hover:text-ink focus-visible:outline-2 focus-visible:outline-action">Copy</button>
    </div>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need to scroll long code lines.) -->
  <pre class="overflow-x-auto p-3.5 font-mono text-[0.8125rem] leading-6 [&_.hljs-keyword]:text-[#5637a7] [&_.hljs-string]:text-[#236a51] [&_.hljs-number]:text-[#aa4624] [&_.hljs-title]:text-[#25569b] [&_.hljs-type]:text-[#25569b] [&_.hljs-meta]:text-[#65519e]" tabindex="0" aria-label={label + ' code'}><code>{@html html}</code></pre>
</div>
