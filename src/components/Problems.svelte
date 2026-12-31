<script lang="ts">
  import type { Migration } from '../lib/app.svelte';
  import { count } from '../lib/format';
  import Icon from './Icon.svelte';

  let { migration }: { migration: Migration } = $props();
  const problems = $derived([...new Set(migration.results.flatMap(result => result.problems))]);
</script>

{#if problems.length}
  <div class="problems" role="status" data-testid="problems">
    <h3><Icon name="alert" /> {count(problems.length)} {problems.length === 1 ? 'thing' : 'things'} didn't convert cleanly</h3>
    <p>The save was made anyway, so you can still try it in CK3. Expect some things to be missing or wrong.</p>
    <details>
      <summary>Show what</summary>
      <ul>{#each problems as problem (problem)}<li>{problem}</li>{/each}</ul>
    </details>
  </div>
{/if}

<style>
  .problems { display: grid; gap: 10px; padding: 16px 18px; border: 1px solid var(--bad); border-radius: 8px; background: var(--surface); }
  h3 { display: flex; align-items: center; gap: 9px; }
  h3 > :global(svg) { flex: none; color: var(--bad); }
  ul { display: grid; gap: 6px; margin-top: 10px; padding-left: 1.2em; overflow-wrap: anywhere; }
</style>
