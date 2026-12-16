import type { ConversionSummary, GameStatus, Library, Phase, Reply, Save } from '../types';
import { STEPS, isPrepared, newGame120, originOf, placeOf, savedInGame, stepIndex, type Place, type Step } from './plan';

/** One campaign's way to 1.21. `save` is replaced by each step's output. */
export class Migration {
  readonly origin: Save;
  readonly first: number;
  save = $state.raw<Save>()!;
  index = $state(0);
  prepared = $state.raw<Save | undefined>();
  /** A new-game save the player picked by hand, if one wasn't found. */
  reference = $state.raw<Save | undefined>();
  /** The player's own pick of the save they made in CK3. */
  picked = $state.raw<Save | undefined>();
  results = $state.raw<ConversionSummary[]>([]);
  place = $state.raw<Place>()!;
  finished = $state(false);
  /** Whether the campaign goes on with the mods it was played with. */
  keepMods = $state(false);

  constructor(origin: Save, saves: Save[]) {
    this.origin = this.save = origin;
    this.place = placeOf(origin, saves);
    if (this.place.kind === 'step') {
      this.index = stepIndex(this.place.step);
      this.prepared = this.place.prepared;
    }
    // A campaign picked up halfway still shows the preparation it has behind it.
    this.first = this.prepared && isPrepared(this.prepared) ? stepIndex('prepare') : this.index;
  }
  get step(): Step { return STEPS[this.index]; }
}

class App {
  readonly desktop = Boolean(window.continuum);
  library = $state.raw<Library>({ folder: null, saves: [] });
  loaded = $state(false);
  game = $state.raw<GameStatus | null>(null);
  bundled = $state.raw<string[]>([]);
  migration = $state.raw<Migration | null>(null);
  error = $state('');
  notice = $state('');
  working = $state<'convert' | 'inspect' | 'lint' | null>(null);
  phase = $state<Phase>('read');

  saves = $derived(this.library.saves);
  /** The save CK3 1.21 made from the prepared one, as soon as it appears. */
  fromGame = $derived(this.migration?.picked || (this.migration?.prepared && savedInGame(this.migration.prepared, this.saves)));
  reference120 = $derived(this.migration?.reference || newGame120(this.saves));
  /** What the current step still needs from the player, if anything. */
  needs = $derived.by((): 'reference' | 'game' | null => {
    const step = this.migration?.step;
    if (!step?.reference) return null;
    if (step.reference === '1.21') return this.game?.supported ? null : 'game';
    return this.bundled.includes(step.reference) || (step.reference === '1.20.0.3' && this.reference120) ? null : 'reference';
  });

  /** Unwraps a reply, showing what went wrong. */
  private take<T>(reply: Reply<T> | undefined): T | null {
    if (!reply) return null;
    if (reply.ok) return reply.value;
    if (reply.cancelled) this.notice = 'Cancelled. Nothing was saved.';
    else this.error = reply.error;
    return null;
  }
  clear = () => { this.error = this.notice = ''; };

  async start() {
    window.continuum?.onProgress(phase => this.phase = phase);
    const [references] = await Promise.all([window.continuum?.bundledReferences(), this.refresh(), this.checkGame()]);
    if (references?.ok) this.bundled = references.value;
    this.loaded = true;
  }
  async refresh() {
    const reply = await window.continuum?.listSaves();
    if (reply?.ok && JSON.stringify(reply.value) !== JSON.stringify(this.library)) this.library = reply.value;
  }
  async checkGame() {
    const reply = await window.continuum?.gameStatus();
    if (reply?.ok) this.game = reply.value;
  }
  async returned() {
    await Promise.all([this.refresh(), this.game?.supported ? undefined : this.checkGame()]);
  }
  async chooseGame() {
    this.clear();
    this.game = this.take(await window.continuum?.chooseGame()) || this.game;
  }
  async launchGame() { this.take(await window.continuum?.launchGame()); }
  async reveal(save: Save) { this.take(await window.continuum?.reveal(save.path)); }

  open = (save: Save) => {
    if (this.working) return;
    this.clear();
    this.migration = new Migration(save, this.saves);
  };
  close = () => {
    if (this.working) return;
    this.clear();
    this.migration = null;
    void this.refresh();
  };
  async browse(title = 'Choose a save') {
    this.clear();
    return this.take(await window.continuum?.browse(title));
  }
  async drop(file: File) {
    if (this.working) return;
    this.clear();
    const save = this.take(await window.continuum?.addDropped(file));
    if (save) this.open(save);
  }
  async pickReference() {
    const save = await this.browse('Choose a new game saved in CK3 1.20.0.3');
    if (!save || !this.migration) return;
    if (save.version !== '1.20.0.3') this.error = `That save is from CK3 ${save.version || 'an unknown version'}. This step needs one from exactly 1.20.0.3.`;
    else this.migration.reference = save;
  }
  async pickFromGame() {
    const save = await this.browse('Choose the save you made in CK3 1.21');
    const prepared = this.migration?.prepared;
    if (!save || !prepared) return;
    if (!/^1\.21(\.|$)/.test(save.version)) this.error = `That save is from CK3 ${save.version || 'an unknown version'}, not 1.21.`;
    else if (save.date !== prepared.date) this.error = 'That save is from a different in-game day. Load the prepared save again and save before unpausing.';
    else this.migration!.picked = save;
  }
  /** For a 1.21 save whose 1.20 original wasn't found next to it. */
  async pickOrigin() {
    const current = this.migration?.origin;
    const save = await this.browse('Choose the 1.20 save it came from');
    if (!save || !current) return;
    if (!/^1\.20(\.|$)/.test(save.version)) this.error = `That save is from CK3 ${save.version || 'an unknown version'}, not 1.20.`;
    else if (save.date !== current.date) this.error = 'The two saves must be from the same in-game day.';
    else this.migration = new Migration(current, [{ ...save, player: current.player, modified: 0 }, current]);
  }

  /** Runs every step the app can do alone, stopping when it needs the player. */
  async run() {
    const migration = this.migration;
    if (!migration || !window.continuum || this.working) return;
    this.clear();
    this.working = 'convert';
    try {
      if (migration.step.id === 'play' && this.fromGame) {
        migration.save = this.fromGame;
        migration.index++;
      }
      while (migration.step.mode && !this.needs) {
        const { mode, id } = migration.step;
        this.phase = 'read';
        const summary = this.take(await window.continuum.convert({
          mode, source: migration.save.path,
          witness: id === 'repair' ? (migration.prepared || originOf(migration.save, this.saves))?.path : undefined,
          keepMods: migration.keepMods,
          reference: id === 'to120' && !this.bundled.includes('1.20.0.3') ? this.reference120?.path : undefined
        }));
        if (!summary) return;
        migration.results = [...migration.results, summary];
        migration.save = summary.output;
        if (id === 'prepare') migration.prepared = summary.output;
        if (id === 'repair') { migration.finished = true; return; }
        migration.index++;
      }
    } catch { this.error = 'The app was interrupted. Close it, open it again and retry.'; }
    finally { this.working = null; await this.refresh(); }
  }
  async cancel() { await window.continuum?.cancel(); }
  /** Runs a one-off task from the details window. */
  async task<T>(kind: 'inspect' | 'lint' | 'convert', work: () => Promise<Reply<T>> | undefined): Promise<T | null> {
    if (this.working) return null;
    this.clear();
    this.working = kind;
    try { return this.take(await work()); } finally { this.working = null; }
  }
}
export const app = new App();
