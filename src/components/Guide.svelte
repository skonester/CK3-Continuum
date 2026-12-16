<script lang="ts">
  import { slide } from 'svelte/transition';
  import { app, type Migration } from '../lib/app.svelte';
  import { gameDate } from '../lib/format';
  import { STEPS, isFinished, type StepId } from '../lib/plan';
  import Details from './Details.svelte';
  import Icon from './Icon.svelte';
  import Result from './Result.svelte';
  import Shield from './Shield.svelte';
  import StepBody from './StepBody.svelte';

  let { migration }: { migration: Migration } = $props();
  const origin = $derived(migration.origin);
  const steps = $derived(STEPS.slice(migration.first));
  const current = $derived(migration.index - migration.first);
  let details = $state(false);

  /** The save each finished step left behind. */
  const outcome = (id: StepId) => {
    if (id === 'play') return migration.save.name;
    if (id === 'prepare') return migration.prepared?.name;
    const mode = STEPS.find(s => s.id === id)?.mode;
    return migration.results.find(r => r.profile === mode)?.output.name;
  };
</script>

<header>
  <Shield arms={origin.arms} size={52} />
  <div>
    <h1>{origin.player || origin.name}</h1>
    <p class="soft">
      {#if origin.title}{origin.title}, {gameDate(origin.date)}.{/if}
      {#if origin.version}Saved in CK3 <span data-testid="source-version">{origin.version}</span>.{/if}
    </p>
  </div>
</header>

{#if migration.finished}
  <Result {migration} />
{:else if migration.place.kind === 'blocked'}
  <section class="message" data-testid="blocked">
    <h2>This save can't be converted</h2>
    <p>{migration.place.reason}</p>
    <button class="button" onclick={app.close}>Pick another save</button>
  </section>
{:else if migration.place.kind === 'done'}
  <section class="message" data-testid="already-done">
    <h2>{isFinished(origin) ? 'This campaign is converted' : 'This save is already on 1.21'}</h2>
    <p>There's nothing left to do. Load it in CK3 and play.</p>
    <div class="actions">
      {#if app.game?.steam}<button class="button primary" onclick={() => app.launchGame()}>Open CK3</button>{/if}
      <button class="button" onclick={() => app.reveal(origin)}>Show the file</button>
    </div>
    {#if !isFinished(origin)}
      <p class="soft">Did CK3 convert it from 1.20, and are buildings or baronies missing? <button class="link" data-testid="pick-origin" onclick={() => app.pickOrigin()}>Choose the 1.20 save it came from</button> to restore them.</p>
    {/if}
  </section>
{:else}
  <ol>
    {#each steps as step, i (step.id)}
      {@const state = i < current ? 'past' : i === current ? 'now' : 'next'}
      <li class={state} data-testid="step-{step.id}" aria-current={state === 'now' ? 'step' : undefined}>
        <span class="mark">{#if state === 'past'}<Icon name="check" size={16} />{:else}{i + 1}{/if}</span>
        <div class="content">
          <h2>{step.title}{#if step.id === 'play' && state !== 'past'}<span class="you">You do this one</span>{/if}</h2>
          {#if state === 'past'}<p class="soft small made">{outcome(step.id) || 'Done'}</p>{/if}
          {#if state === 'now'}<div transition:slide={{ duration: 220 }}><StepBody {step} {migration} /></div>{/if}
        </div>
      </li>
    {/each}
  </ol>
{/if}

{#if origin.readable}
  <button class="link details" data-testid="details" disabled={!!app.working} onclick={() => details = true}>Save details and troubleshooting</button>
  {#if details}<Details save={migration.save} onclose={() => details = false} />{/if}
{/if}

<style>
  header { display: flex; align-items: center; gap: 18px; }
  .message { display: grid; gap: 12px; justify-items: start; }
  ol { display: grid; padding: 0; list-style: none; }
  li { position: relative; display: flex; gap: 16px; padding-bottom: 22px; }
  /* The line joining one step to the next. */
  li:not(:last-child)::before { content: ''; position: absolute; top: 34px; bottom: 4px; left: 14px; width: 2px; background: var(--line); }
  li.past:not(:last-child)::before { background: var(--good); }
  .mark { flex: none; display: grid; place-items: center; width: 30px; height: 30px; border: 2px solid var(--line); border-radius: 50%; color: var(--soft); font-size: 14px; font-weight: 600; }
  .now .mark { border-color: transparent; background: var(--button); color: #fff; }
  .past .mark { border-color: var(--good); color: var(--good); }
  .content { flex: 1; min-width: 0; padding-top: 2px; }
  .next h2, .past h2 { color: var(--soft); font-size: 17px; font-weight: 500; line-height: 26px; }
  .you { margin-left: 10px; color: var(--soft); font-size: 14px; font-weight: 400; }
  .made { overflow-wrap: anywhere; }
  .details { justify-self: start; font-size: 13px; color: var(--soft); }
</style>
