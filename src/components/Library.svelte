<script lang="ts">
  import { flip } from 'svelte/animate';
  import { fade } from 'svelte/transition';
  import { app } from '../lib/app.svelte';
  import { ago, gameDate } from '../lib/format';
  import { inProgress, savedInGame, statusOf } from '../lib/plan';
  import type { Save } from '../types';
  import Icon from './Icon.svelte';
  import Shield from './Shield.svelte';

  let query = $state('');
  const waiting = $derived(inProgress(app.saves));
  // The save made in CK3 belongs to the conversion above it, not to the list.
  const claimed = $derived(new Set(waiting.flatMap(s => [s, savedInGame(s, app.saves)])));
  const others = $derived(app.saves.filter(s => !claimed.has(s)));
  const shown = $derived(others.filter(s => `${s.player} ${s.title} ${s.name} ${s.version}`.toLowerCase().includes(query.trim().toLowerCase())));

  async function browse() {
    const save = await app.browse('Choose the save to convert');
    if (save) app.open(save);
  }
</script>

<!-- Saves appear and change as the player saves in CK3. -->
<svelte:window onfocus={() => app.refresh()} />

{#snippet row(save: Save, note: string, tone: string)}
  <button class="row" data-testid="save" onclick={() => app.open(save)}>
    <Shield arms={save.arms} />
    <span class="who">
      <strong>{save.player || save.name}</strong>
      {#if save.title}<span class="soft">{save.title}, {gameDate(save.date)}</span>{/if}
      {#if save.player}<span class="soft small">{save.name}</span>{/if}
    </span>
    <span class="state">
      <span class={tone}>{note}</span>
      <span class="soft small">{[save.version && `CK3 ${save.version}`, ago(save.modified)].filter(Boolean).join(' · ')}</span>
    </span>
    <Icon name="next" size={16} />
  </button>
{/snippet}

<header>
  <h1>Bring an old campaign to CK3 1.21</h1>
  <p class="soft">Pick a save to start. The app works on a copy and never changes your original.</p>
</header>

{#if waiting.length}
  <section aria-labelledby="waiting">
    <h2 id="waiting">Pick up where you left off</h2>
    <ul>
      {#each waiting as save (save.path)}
        <li animate:flip={{ duration: 200 }}>
          {@render row(save, savedInGame(save, app.saves) ? 'Ready to finish' : 'Load it in CK3 next', 'go')}
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if others.length}
  <section aria-labelledby="saves">
    <div class="bar">
      <h2 id="saves">Your saves</h2>
      {#if others.length > 7}
        <label class="search"><Icon name="search" size={16} /><input type="search" aria-label="Search saves" placeholder="Search" bind:value={query} /></label>
      {/if}
    </div>
    <ul>
      {#each shown as save (save.path)}
        {@const status = statusOf(save, app.saves)}
        <li animate:flip={{ duration: 200 }} in:fade={{ duration: 120 }}>{@render row(save, status.text, status.tone)}</li>
      {:else}
        <li class="none soft">No save matches “{query}”.</li>
      {/each}
    </ul>
  </section>
{:else if app.loaded && !waiting.length}
  <section class="empty">
    <h2>{app.library.folder ? 'Your CK3 save folder is empty' : 'No CK3 save folder on this PC'}</h2>
    <p class="soft">Choose a save file yourself to get started.</p>
  </section>
{/if}

<div class="actions">
  <button class="button" class:primary={app.loaded && !app.saves.length} data-testid="browse" disabled={!app.desktop} onclick={browse}><Icon name="folder" />Choose a file…</button>
  <span class="soft">or drop a .ck3 file anywhere in this window</span>
</div>

<style>
  header { display: grid; gap: 6px; }
  section { display: grid; gap: 10px; }
  .bar { display: flex; align-items: center; justify-content: space-between; min-height: 34px; }
  .search { display: flex; align-items: center; gap: 8px; padding: 0 10px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); color: var(--soft); }
  .search:focus-within { outline: 2px solid var(--accent); outline-offset: 1px; }
  .search input { width: 170px; padding: 6px 0; border: 0; background: none; color: var(--text); outline: 0; }
  ul { padding: 0; list-style: none; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); overflow: clip; }
  li + li { border-top: 1px solid var(--line); }
  .none { padding: 20px; }
  .row { display: flex; align-items: center; gap: 14px; width: 100%; padding: 12px 14px; border: 0; background: none; text-align: left; }
  .row:hover { background: var(--hover); }
  .row:focus-visible { outline-offset: -2px; }
  .row > :global(svg:last-child) { color: var(--soft); }
  .who, .state { display: grid; min-width: 0; }
  .who { flex: 1; }
  .who > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state { flex: none; text-align: right; }
  .go { color: var(--accent); font-weight: 500; }
  .quiet, .blocked { color: var(--soft); }
  .empty { gap: 4px; }
</style>
