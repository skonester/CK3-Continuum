<script lang="ts">
  import { onMount } from 'svelte';
  import { fly } from 'svelte/transition';
  import { version } from '../package.json';
  import Alert from './components/Alert.svelte';
  import Guide from './components/Guide.svelte';
  import Icon from './components/Icon.svelte';
  import Library from './components/Library.svelte';
  import { app } from './lib/app.svelte';

  let dragging = $state(0);
  onMount(() => { void app.start(); });
  $effect(() => { void app.migration; scrollTo(0, 0); });

  function drop(event: DragEvent) {
    event.preventDefault();
    dragging = 0;
    const file = event.dataTransfer?.files[0];
    if (file) void app.drop(file);
  }
</script>

<svelte:head><title>{app.migration ? `${app.migration.origin.player || app.migration.origin.name} - CK3 Continuum` : 'CK3 Continuum'}</title></svelte:head>
<!-- Coming back from CK3 or Steam: there may be new saves, or a newly installed or updated game. -->
<svelte:window onfocus={() => app.returned()} ondragenter={() => dragging++} ondragleave={() => dragging--} ondragover={event => event.preventDefault()} ondrop={drop} />

<div class="top">
  {#if app.migration}
    <button class="back" data-testid="back" disabled={!!app.working} onclick={app.close}><Icon name="back" />All saves</button>
  {:else}
    <strong>CK3 Continuum</strong>
  {/if}
  <span class="soft small" data-testid="about">{[app.game?.version && `CK3 ${app.game.version} installed`, `v${version}`].filter(Boolean).join(' · ')}</span>
</div>

{#key app.migration}
  <main in:fly={{ y: 10, duration: 200 }}>
    {#if !app.desktop}<p class="soft">This is a browser preview. Saves can only be opened in the desktop app.</p>{/if}
    <Alert />
    {#if app.migration}<Guide migration={app.migration} />{:else}<Library />{/if}
  </main>
{/key}

{#if dragging > 0 && !app.working}<div class="dropzone">Drop the save to open it</div>{/if}

<style>
  .top { position: sticky; top: 0; z-index: 1; display: flex; align-items: center; justify-content: space-between; min-height: 52px; padding: 0 24px; border-bottom: 1px solid var(--line); background: var(--bg); }
  .back { display: flex; align-items: center; gap: 8px; margin-left: -10px; padding: 6px 10px; border: 0; border-radius: 6px; background: none; font-weight: 500; }
  .back:hover:enabled { background: var(--hover); }
  main { display: grid; grid-template-columns: minmax(0, 1fr); gap: 28px; width: min(720px, 100% - 48px); margin: 0 auto; padding: 36px 0 56px; }
  .dropzone { position: fixed; inset: 12px; z-index: 2; display: grid; place-items: center; border: 2px dashed var(--accent); border-radius: 12px; background: color-mix(in srgb, var(--bg) 88%, transparent); font-size: 20px; font-weight: 600; pointer-events: none; }
</style>
