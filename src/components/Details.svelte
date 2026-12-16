<script lang="ts">
  import { onMount } from 'svelte';
  import type { CompatibilityReport } from '../../native/index';
  import { app } from '../lib/app.svelte';
  import { count, megabytes } from '../lib/format';
  import type { ConversionMode, InspectedSave, Save } from '../types';
  import Alert from './Alert.svelte';
  import Icon from './Icon.svelte';

  let { save, onclose }: { save: Save; onclose: () => void } = $props();
  let dialog: HTMLDialogElement;
  let inspected = $state.raw<InspectedSave | null>(null);
  let audit = $state.raw<CompatibilityReport | null>(null);
  let query = $state('');
  const sections = $derived((inspected?.inspection.sections || []).filter(s => s.key.toLowerCase().includes(query.trim().toLowerCase())));
  const before119 = $derived(/^1\.(16|17|18)(\.|$)/.test(save.version));

  onMount(async () => {
    dialog.showModal();
    inspected = await app.task('inspect', () => window.continuum?.inspect(save.path));
  });
  async function check() { audit = await app.task('lint', () => window.continuum?.lint(save.path)); }
  async function exportReport() {
    const name = await app.task('inspect', () => window.continuum?.exportReport(save.path));
    if (name) app.notice = `Report saved as ${name}. It includes your save's name and details.`;
  }
  async function copy(mode: ConversionMode) {
    const made = await app.task('convert', () => window.continuum?.convert({ mode, source: save.path }));
    if (made) app.notice = `Saved ${made.outputName}.`;
  }
</script>

<dialog bind:this={dialog} aria-labelledby="details-title" {onclose} oncancel={event => { if (app.working) event.preventDefault(); }}>
  <header>
    <h2 id="details-title">Save details</h2>
    <button class="close" aria-label="Close" disabled={!!app.working} onclick={() => { app.clear(); dialog.close(); }}><Icon name="close" /></button>
  </header>
  <div class="scroll">
    <p class="soft path">{save.path}</p>
    <Alert />
    {#if app.working}
      <p role="status">Working… <button class="link" onclick={() => app.cancel()}>Cancel</button></p>
    {/if}

    <section>
      <h3>Check for problems</h3>
      <p class="soft">Looks for broken links between characters, titles, faiths and contracts, and for content CK3 has removed.</p>
      {#if audit}
        <p data-testid="audit"><strong>{count(audit.errorCount)} errors, {count(audit.warningCount)} warnings</strong></p>
        {#each audit.findings as finding}
          <details><summary><span class:bad={finding.severity === 'error'}>{finding.severity === 'error' ? 'Error' : 'Warning'}</span>: {finding.message} ({count(finding.count)})</summary><ul>{#each finding.examples as example}<li>{example}</li>{/each}</ul></details>
        {/each}
        <details><summary>What was checked</summary><ul>{#each audit.checked as item}<li>{item}</li>{/each}{#each audit.skipped as item}<li class="soft">Skipped: {item}</li>{/each}</ul></details>
      {/if}
      <div class="actions">
        <button class="button" data-testid="check" disabled={!!app.working} onclick={check}>Check this save</button>
        <button class="button" data-testid="export" disabled={!!app.working || !inspected} onclick={exportReport}>Export a report…</button>
      </div>
    </section>

    <section>
      <h3>Test copies</h3>
      <p class="soft">For tracking down a save that won't load. If an unchanged copy fails too, the conversion isn't the cause.</p>
      <div class="actions">
        <button class="button" data-testid="copy-unchanged" disabled={!!app.working} onclick={() => copy('roundtrip')}>Make an unchanged copy</button>
        {#if before119}<button class="button" data-testid="copy-structure" disabled={!!app.working} onclick={() => copy('experimental-1.16.1-to-1.19.0.6')}>Update to 1.19 without new regions</button>{/if}
      </div>
    </section>

    {#if inspected}
      {@const { inspection } = inspected}
      <section>
        <h3>File</h3>
        <dl>
          <dt>Size</dt><dd>{megabytes(inspection.fileBytes)}, {megabytes(inspection.gamestateBytes)} unpacked</dd>
          {#each inspection.metadata as field}<dt>{field.key}</dt><dd>{field.value}</dd>{/each}
          <dt>SHA-256</dt><dd>{inspection.gamestateSha256}</dd>
        </dl>
      </section>
      <section>
        <h3>Sections</h3>
        <input type="search" aria-label="Filter sections" placeholder="Filter sections" bind:value={query} />
        <table>
          <thead><tr><th>Name</th><th>Entries</th></tr></thead>
          <tbody>{#each sections as section (section.key)}<tr><td>{section.key}</td><td>{count(section.childEntries)}</td></tr>{/each}</tbody>
        </table>
      </section>
    {/if}
  </div>
</dialog>

<style>
  dialog { width: min(680px, calc(100vw - 48px)); height: min(760px, calc(100vh - 48px)); margin: auto; padding: 0; border: 1px solid var(--line); border-radius: 10px; background: var(--bg); color: var(--text); overflow: hidden; }
  dialog[open] { display: flex; flex-direction: column; }
  dialog::backdrop { background: #0008; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 14px 20px; border-bottom: 1px solid var(--line); }
  .close { display: grid; padding: 6px; border: 0; border-radius: 6px; background: none; }
  .close:hover:enabled { background: var(--hover); }
  .scroll { display: grid; align-content: start; gap: 26px; padding: 20px; overflow-y: auto; }
  section { display: grid; gap: 10px; min-width: 0; }
  .path { font-size: 13px; overflow-wrap: anywhere; }
  .bad { color: var(--bad); }
  ul { margin: 6px 0; padding-left: 1.3em; overflow-wrap: anywhere; }
  dl { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 4px 18px; font-size: 13px; }
  dt { color: var(--soft); }
  dd { overflow-wrap: anywhere; }
  input { padding: 7px 10px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th { color: var(--soft); font-weight: 500; text-align: left; }
  th, td { padding: 4px 0; border-bottom: 1px solid var(--line); }
  th:last-child, td:last-child { text-align: right; font-variant-numeric: tabular-nums; }
</style>
