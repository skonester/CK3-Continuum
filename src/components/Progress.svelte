<script lang="ts">
  import { app } from '../lib/app.svelte';

  let seconds = $state(0);
  $effect(() => {
    const started = Date.now();
    const timer = setInterval(() => seconds = Math.floor((Date.now() - started) / 1000), 500);
    return () => clearInterval(timer);
  });
</script>

<div class="progress">
  <p role="status"><strong>{app.phase === 'read' ? 'Reading your save' : 'Converting a copy'}</strong></p>
  <div class="track"><span></span></div>
  <div class="actions">
    <button class="button" onclick={() => app.cancel()}>Cancel</button>
    <span class="soft small">{seconds} s</span>
  </div>
</div>

<style>
  .progress { display: grid; gap: 12px; }
  .track { height: 4px; border-radius: 2px; background: var(--line); overflow: hidden; }
  .track span { display: block; width: 35%; height: 100%; border-radius: 2px; background: var(--accent); animation: sweep 1.5s ease-in-out infinite; }
  .small { font-variant-numeric: tabular-nums; }
  @keyframes sweep { from { translate: -100%; } to { translate: 290%; } }
</style>
