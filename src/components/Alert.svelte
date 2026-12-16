<script lang="ts">
  import { slide } from 'svelte/transition';
  import { app } from '../lib/app.svelte';
  import Icon from './Icon.svelte';
</script>

{#if app.error || app.notice}
  <div class="alert" class:bad={app.error} role={app.error ? 'alert' : 'status'} transition:slide={{ duration: 160 }}>
    <Icon name={app.error ? 'alert' : 'check'} />
    <p>{app.error || app.notice}</p>
    <button aria-label="Dismiss" onclick={app.clear}><Icon name="close" size={16} /></button>
  </div>
{/if}

<style>
  .alert { display: flex; gap: 12px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
  .alert.bad { border-color: var(--bad); background: var(--bad-bg); }
  .alert > :global(svg) { margin-top: 2px; color: var(--good); }
  .alert.bad > :global(svg) { color: var(--bad); }
  p { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  button { align-self: start; display: grid; padding: 4px; border: 0; background: none; color: var(--soft); }
</style>
