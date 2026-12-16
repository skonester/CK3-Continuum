<script lang="ts">
  import { fade } from 'svelte/transition';
  import { app, type Migration } from '../lib/app.svelte';
  import { ago, count } from '../lib/format';
  import { savedTooLate, type Step } from '../lib/plan';
  import Icon from './Icon.svelte';
  import Progress from './Progress.svelte';

  let { step, migration }: { step: Step; migration: Migration } = $props();
  const about: Record<string, string> = {
    to119: 'Adds the map regions that came with 1.19, ruled by new families. Your own rulers, families and realms stay as they are.',
    to120: 'Moves your faiths into the faith and rite system that came with 1.20.',
    prepare: 'CK3 1.21 loses wonders, buildings and roads when it loads a 1.20 save. This makes a copy that keeps them.',
    repair: 'Restores what CK3 dropped when it loaded the prepared save, such as holding levels, buildings and baronies.'
  };
  const faces = $derived(migration.results.at(-1)?.faces || []);
  const tooLate = $derived(migration.prepared && !app.fromGame ? savedTooLate(migration.prepared, app.saves) : undefined);

  // While the player is in CK3 or starting a new game, watch for the save they come back with.
  $effect(() => {
    if (app.working || (step.id !== 'play' && app.needs !== 'reference')) return;
    const timer = setInterval(() => app.refresh(), 2000);
    return () => clearInterval(timer);
  });
</script>

<div class="body">
  {#if app.working === 'convert'}
    <Progress />
  {:else if step.id === 'play'}
    {#if faces.length}
      <div class="need" data-testid="faces">
        <h3>About the faces</h3>
        {#each faces as note (note)}<p>{note}.</p>{/each}
      </div>
    {/if}
    {#if app.fromGame}
      <div class="found" in:fade={{ duration: 200 }} data-testid="found">
        <Icon name="check" />
        <p><strong>{app.fromGame.name}</strong><br /><span class="soft small">Saved in CK3 {app.fromGame.version}, {ago(app.fromGame.modified)}</span></p>
      </div>
      <p>Found the save you made in CK3. The app can finish from here.</p>
      <div class="actions">
        <button class="button primary" data-testid="run" onclick={() => app.run()}>Finish the conversion</button>
        <button class="link" onclick={() => app.pickFromGame()}>Use a different save</button>
      </div>
    {:else}
      <ol>
        <li>Open CK3 and load <strong>{migration.prepared?.name}</strong></li>
        <li><strong>Don't unpause.</strong> Time must not move forward.</li>
        <li>Save the game under a new name.</li>
        <li>Come back here. The app finds your new save by itself.</li>
      </ol>
      {#if tooLate}
        <p class="warn" role="status"><Icon name="alert" /><span><strong>{tooLate.name}</strong> is from a different in-game day, so it can't be used. Load the prepared save again and save before unpausing.</span></p>
      {/if}
      <div class="actions">
        {#if app.game?.steam}<button class="button primary" onclick={() => app.launchGame()}>Open CK3</button>{/if}
        <span class="waiting soft" role="status"><span class="dot"></span>Waiting for your new save</span>
      </div>
      <p class="soft small">Saved it in another folder? <button class="link" data-testid="pick-from-game" onclick={() => app.pickFromGame()}>Choose the file</button></p>
    {/if}
  {:else}
    <p>{about[step.id]}</p>
    {#if app.needs === 'reference'}
      <div class="need" data-testid="need-reference">
        <h3>First, the app needs a new game from CK3 1.20.0.3</h3>
        <p>It compares your campaign with a healthy save from that version. Any ruler will do.</p>
        <ol>
          <li>In Steam, open CK3's Properties, then Betas, and switch to 1.20.0.3 if it's listed.</li>
          <li>Start a new game, save it straight away and quit.</li>
          <li>Come back here. The app finds the save by itself.</li>
        </ol>
        <div class="actions">
          <span class="waiting soft" role="status"><span class="dot"></span>Waiting for a 1.20.0.3 save</span>
          <button class="link" data-testid="pick-reference" onclick={() => app.pickReference()}>Choose the file</button>
        </div>
      </div>
      <p class="soft small">You can also stop here and play <strong>{migration.save.name}</strong> in CK3 1.19.0.6.</p>
    {:else if app.needs === 'game'}
      <div class="need" data-testid="need-game">
        <h3>{app.game?.version ? `You have CK3 ${app.game.version}, and this step needs 1.21` : "The app can't find CK3 on this PC"}</h3>
        <p>It reads the 1.21 building and title rules from your installed game.{#if app.game?.version}{' '}Update CK3 in Steam, then check again.{/if}</p>
        <div class="actions">
          <button class="button primary" data-testid="choose-game" onclick={() => app.chooseGame()}>Choose the CK3 folder</button>
          <button class="button" onclick={() => app.checkGame()}>Check again</button>
        </div>
      </div>
    {:else}
      {#if migration.save.mods && step.id !== 'repair'}
        <fieldset data-testid="mods">
          <legend>This campaign used {count(migration.save.mods)} {migration.save.mods === 1 ? 'mod' : 'mods'}</legend>
          <label><input type="radio" bind:group={migration.keepMods} value={false} /><span><strong>Play without them</strong><br /><span class="soft small">Takes the mods out of the save. Nothing to install or update. Faces are converted to plain CK3.</span></span></label>
          <label><input type="radio" bind:group={migration.keepMods} value={true} /><span><strong>Keep using mods</strong><br /><span class="soft small">Turn on the mods you want in the CK3 launcher first. Faces are converted to match them.</span></span></label>
        </fieldset>
      {/if}
      <div class="actions">
        <button class="button primary" data-testid="run" disabled={!!app.working} onclick={() => app.run()}>{step.id === 'repair' ? 'Finish the conversion' : 'Convert'}</button>
        <span class="soft small">{app.library.folder ? 'The new save goes in your CK3 save folder.' : 'You choose where the new save goes.'}</span>
      </div>
    {/if}
  {/if}
</div>

<style>
  .body { display: grid; gap: 14px; padding: 8px 0 10px; }
  ol { display: grid; gap: 6px; padding-left: 1.4em; }
  fieldset { display: grid; gap: 10px; min-width: 0; margin: 0; padding: 14px 16px 16px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
  legend { padding: 0 6px; }
  label { display: flex; gap: 10px; cursor: pointer; }
  label input { flex: none; margin: 4px 0 0; accent-color: var(--accent); }
  li::marker { color: var(--soft); }
  strong { overflow-wrap: anywhere; }
  .need { display: grid; gap: 10px; padding: 16px 18px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
  .found { display: flex; gap: 12px; padding: 12px 14px; border: 1px solid var(--good); border-radius: 8px; background: var(--surface); }
  .found > :global(svg) { margin-top: 3px; color: var(--good); }
  .warn { display: flex; gap: 10px; color: var(--bad); }
  .warn > :global(svg) { margin-top: 2px; }
  .waiting { display: inline-flex; align-items: center; gap: 9px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--accent); animation: pulse 1.6s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: .25; } }
</style>
