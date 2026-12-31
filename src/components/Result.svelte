<script lang="ts">
  import { scale } from 'svelte/transition';
  import { app, type Migration } from '../lib/app.svelte';
  import { count } from '../lib/format';
  import { STEPS } from '../lib/plan';
  import Icon from './Icon.svelte';
  import Problems from './Problems.svelte';

  let { migration }: { migration: Migration } = $props();
  const last = $derived(migration.results.at(-1));
  const problems = $derived(last?.compatibilityAfter?.errorCount || 0);
  const titleOf = (profile: string) => STEPS.find(s => s.mode === profile)?.title || profile;
</script>

<section aria-label="Conversion result" data-testid="result">
  <div class="headline">
    <span in:scale={{ start: 0.6, duration: 260 }}><Icon name="check" size={26} /></span>
    <h2>Your campaign is ready for CK3 1.21</h2>
  </div>
  <p>Load <strong>{migration.save.name}</strong> in CK3 and play.</p>
  <div class="actions">
    {#if app.game?.steam}<button class="button primary" onclick={() => app.launchGame()}>Open CK3</button>{/if}
    <button class="button" onclick={() => app.reveal(migration.save)}>Show the file</button>
    <button class="button" onclick={app.close}>Convert another save</button>
  </div>
  <Problems {migration} />
  <p class="soft">Keep your original save. Conversion is still experimental, so look over your realm and play a few months before you rely on the new one. Some old buildings don't exist in 1.21, and a few titles may have changed hands.</p>
  <details>
    <summary>What changed</summary>
    {#each migration.results as result (result.outputName)}
      <h3>{titleOf(result.profile)}</h3>
      <table><tbody>
        {#each Object.entries(result.counts) as [rule, n] (rule)}<tr><td>{rule}</td><td>{count(n)}</td></tr>{/each}
      </tbody></table>
    {/each}
    {#if problems}<p>The app's own check still finds {count(problems)} problems in the save.</p>{/if}
    <p class="soft small">The full report is next to the save: {last?.reportName}</p>
  </details>
</section>

<style>
  section { display: grid; gap: 16px; }
  .headline { display: flex; align-items: center; gap: 12px; }
  .headline span { display: grid; color: var(--good); }
  strong { overflow-wrap: anywhere; }
  details { padding-top: 14px; border-top: 1px solid var(--line); }
  details h3 { margin: 16px 0 4px; }
  table { width: 100%; border-collapse: collapse; }
  td { padding: 4px 0; border-bottom: 1px solid var(--line); }
  td:last-child { text-align: right; font-variant-numeric: tabular-nums; }
  details p { margin-top: 12px; overflow-wrap: anywhere; }
</style>
