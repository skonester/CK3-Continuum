const { test } = require('node:test');
const assert = require('node:assert/strict');
const plan = import('../src/lib/plan.ts');

let clock = 0;
const save = (version, more = {}) => ({ path: version + clock, name: 's', modified: ++clock, bytes: 1, readable: true, version, date: '1320.3.12', player: 'Ana', title: 'T', ironman: false, arms: null, profile: null, ...more });
const PREPARE = 'prepare-1.20-to-1.21', REPAIR = 'repair-1.21';

test('each version starts at the right step', async () => {
  const { placeOf } = await plan;
  const at = (version, more) => { const s = save(version, more), p = placeOf(s, [s]); return p.step || p.kind; };
  assert.deepEqual(['1.16.1', '1.18.4', '1.19.0.6', '1.20.1.1', '1.21.2'].map(v => at(v)), ['to119', 'to119', 'to120', 'prepare', 'done']);
  assert.deepEqual(['1.15.0', '1.19.0.5', '1.22.0'].map(v => at(v)), ['blocked', 'blocked', 'blocked']);
  assert.deepEqual([at('1.20.1.1', { profile: PREPARE }), at('1.21.2', { profile: REPAIR }), at('1.20.1.1', { ironman: true }), at('', { readable: false })], ['play', 'done', 'blocked', 'blocked']);
});
test('a prepared save waits for the one CK3 makes from it', async () => {
  const { placeOf, savedInGame, savedTooLate, inProgress, statusOf } = await plan;
  const before = save('1.21.2'), original = save('1.20.1.1'), prepared = save('1.20.1.1', { profile: PREPARE });
  const saves = [before, original, prepared];
  assert.equal(savedInGame(prepared, saves), undefined, 'an older 1.21 save is not it');
  assert.deepEqual(inProgress(saves), [prepared]);
  assert.equal(statusOf(original, saves).text, 'Conversion started');
  saves.push(save('1.21.2', { date: '1320.3.19' }));
  assert.equal(savedInGame(prepared, saves), undefined);
  assert.equal(savedTooLate(prepared, saves), saves[3]);
  const fromGame = save('1.21.2');
  saves.push(fromGame);
  assert.equal(savedInGame(prepared, saves), fromGame);
  const place = placeOf(fromGame, saves);
  assert.deepEqual([place.step, place.prepared], ['repair', prepared], 'the prepared save is preferred to the original');
  saves.push(save('1.21.2', { profile: REPAIR }));
  assert.deepEqual(inProgress(saves), []);
  assert.equal(statusOf(original, saves).text, 'Converted copy exists');
});
test('overwriting the prepared save in CK3 falls back to the original', async () => {
  const { placeOf } = await plan;
  const original = save('1.20.1.1'), overwritten = save('1.21.2', { profile: PREPARE });
  const place = placeOf(overwritten, [original, overwritten]);
  assert.deepEqual([place.step, place.prepared], ['repair', original]);
});
