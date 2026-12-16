// Works out, from the saves alone, where a campaign is on its way to 1.21.
import type { ConversionMode, Save } from '../types';

export type StepId = 'to119' | 'to120' | 'prepare' | 'play' | 'repair';
export interface Step { id: StepId; title: string; mode?: ConversionMode; reference?: string }
/** In order. "play" is the only one the player does, inside CK3. */
export const STEPS: Step[] = [
  { id: 'to119', title: 'Update to 1.19', mode: 'experimental-random-regions-1.16.1-to-1.19.0.6', reference: '1.19.0.6' },
  { id: 'to120', title: 'Update to 1.20', mode: 'experimental-1.19.0.6-to-1.20.0.3', reference: '1.20.0.3' },
  { id: 'prepare', title: 'Prepare for 1.21', mode: 'prepare-1.20-to-1.21', reference: '1.21' },
  { id: 'play', title: 'Load and save it in CK3' },
  { id: 'repair', title: 'Finish the conversion', mode: 'repair-1.21', reference: '1.21' }
];
export const stepIndex = (id: StepId) => STEPS.findIndex(step => step.id === id);

const on = (save: Save, minor: string) => save.version === minor || save.version.startsWith(minor + '.');
export const isPrepared = (save: Save) => on(save, '1.20') && save.profile === 'prepare-1.20-to-1.21';
export const isFinished = (save: Save) => on(save, '1.21') && save.profile === 'repair-1.21';
const sameMoment = (a: Save, b: Save) => a.date === b.date && a.player === b.player;

/** The save CK3 1.21 wrote from a prepared one: same ruler and day, saved later. */
export const savedInGame = (prepared: Save, saves: Save[]) =>
  saves.find(s => on(s, '1.21') && !isFinished(s) && sameMoment(s, prepared) && s.modified > prepared.modified);
/** Same ruler, saved later in 1.21, but the player let time pass first. */
export const savedTooLate = (prepared: Save, saves: Save[]) =>
  saves.find(s => on(s, '1.21') && !isFinished(s) && s.player === prepared.player && s.date !== prepared.date && s.modified > prepared.modified);
/** The 1.20 save a 1.21 one came from, preferring the one this app prepared. */
export function originOf(save: Save, saves: Save[]) {
  const matches = saves.filter(s => on(s, '1.20') && sameMoment(s, save) && s.modified < save.modified);
  return matches.find(isPrepared) || matches[0];
}
/** A new 1.20.0.3 game. The app can't ship one, so it looks for the player's. */
export const newGame120 = (saves: Save[]) =>
  saves.find(s => s.version === '1.20.0.3' && !s.profile && ['867.1.1', '1066.9.15', '1178.10.1'].includes(s.date));

export type Place =
  | { kind: 'step'; step: StepId; prepared?: Save }
  | { kind: 'done' }
  | { kind: 'blocked'; reason: string };
export function placeOf(save: Save, saves: Save[]): Place {
  if (!save.readable) return { kind: 'blocked', reason: "This save can't be read. Ironman saves aren't supported." };
  if (save.ironman) return { kind: 'blocked', reason: "Ironman saves aren't supported." };
  if (/^1\.(16|17|18)(\.|$)/.test(save.version)) return { kind: 'step', step: 'to119' };
  if (save.version === '1.19.0.6') return { kind: 'step', step: 'to120' };
  if (on(save, '1.19')) return { kind: 'blocked', reason: 'Load this save in CK3 1.19.0.6, save it again, then use that one.' };
  if (isPrepared(save)) return { kind: 'step', step: 'play', prepared: save };
  if (on(save, '1.20')) return { kind: 'step', step: 'prepare' };
  if (on(save, '1.21')) {
    const prepared = isFinished(save) ? undefined : originOf(save, saves);
    return prepared ? { kind: 'step', step: 'repair', prepared } : { kind: 'done' };
  }
  const minor = Number(/^1\.(\d+)/.exec(save.version)?.[1]);
  return { kind: 'blocked', reason: minor > 21 ? `CK3 ${save.version} is newer than this app knows.` : 'Saves from before 1.16 are too old to convert.' };
}
/** Conversions waiting on the player: prepared, with no finished save for the same ruler and day. */
export const inProgress = (saves: Save[]) =>
  saves.filter(s => isPrepared(s) && !saves.some(f => isFinished(f) && sameMoment(f, s)));
/** The short note beside a save in the list. */
export function statusOf(save: Save, saves: Save[]): { text: string; tone: 'go' | 'quiet' | 'blocked' } {
  const place = placeOf(save, saves);
  if (place.kind === 'blocked') return { text: save.readable && !save.ironman ? 'Not supported' : 'Ironman or unreadable', tone: 'blocked' };
  if (place.kind === 'done') return { text: isFinished(save) ? 'Converted' : 'Already 1.21', tone: 'quiet' };
  if (saves.some(f => isFinished(f) && f !== save && sameMoment(f, save))) return { text: 'Converted copy exists', tone: 'quiet' };
  if (place.step === 'prepare' && saves.some(p => isPrepared(p) && sameMoment(p, save))) return { text: 'Conversion started', tone: 'quiet' };
  if (place.step === 'repair' || (place.prepared && savedInGame(place.prepared, saves))) return { text: 'Ready to finish', tone: 'go' };
  if (place.step === 'play') return { text: 'Waiting for CK3', tone: 'go' };
  return { text: 'Can be converted', tone: 'go' };
}
