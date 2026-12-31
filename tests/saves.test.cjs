const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { readFields, readSave, listSaves, isReference, freeName } = require('../electron/saves.cjs');

async function folder() {
  const base = path.join(__dirname, '../test-output');
  await fs.mkdir(base, { recursive: true });
  return fs.mkdtemp(path.join(base, 'saves-'));
}
function save(version, { kind = '00', date = '1066.9.15', extra = '' } = {}) {
  const meta = `meta_data={\n\tversion="${version}"\n\tmeta_date=${date}\n\tmeta_player_name="King \\"Bárbara\\""\n\tmeta_title_name="Test"\n\tmeta_coat_of_arms={ pattern="pattern_solid.dds" color1=green color2=yellow colored_emblem={ color1=white } colored_emblem={ color1=red } }\n${extra}}\n`;
  return 'SAV01' + kind + '00000000' + Buffer.byteLength(meta).toString(16).padStart(8, '0') + '\n' + meta + 'provinces={ version="9.9" }\n';
}
test('metadata fields keep their path and first value', () => {
  const fields = readFields('meta_data={ a=1 b={ a="two" c={ x y } } list={ 1 2 } a=3 }');
  assert.deepEqual([fields.get('a'), fields.get('b/a'), fields.has('list')], ['1', 'two', false]);
});
test('saves are listed newest first from their header, and unreadable ones are marked', async () => {
  const root = await folder();
  await fs.writeFile(path.join(root, 'old.ck3'), save('1.20.1.1', { extra: '\tmods={ "mod/a.mod" "mod/b.mod" }\n' }));
  await fs.utimes(path.join(root, 'old.ck3'), 1000, 1000);
  await fs.writeFile(path.join(root, 'binary.CK3'), save('1.21.2', { kind: '03' }));
  await fs.utimes(path.join(root, 'binary.CK3'), 2000, 2000);
  await fs.writeFile(path.join(root, 'notes.txt'), 'no');
  const [binary, old] = await listSaves(root);
  assert.equal(binary.readable, false);
  assert.equal(old.mods, 2);
  assert.deepEqual([old.name, old.version, old.player, old.date, old.profile], ['old', '1.20.1.1', 'King "Bárbara"', '1066.9.15', null]);
  assert.deepEqual(old.arms, { pattern: 'pattern_solid.dds', color1: 'green', color2: 'yellow', emblem: 'white' });
  await fs.writeFile(path.join(root, 'broken.ck3'), 'not a save');
  assert.equal((await readSave(path.join(root, 'broken.ck3'))).readable, false);
  assert.deepEqual(await listSaves(path.join(root, 'missing')), []);
});
test('our own saves are recognised by report, or by name when the report was left behind', async () => {
  const root = await folder();
  const write = async (name, profile) => {
    const file = path.join(root, name + '.ck3');
    await fs.writeFile(file, save('1.20.1.1'));
    if (profile) await fs.writeFile(file + '.conversion.json', JSON.stringify({ kind: 'x', profile }, null, 2));
    return (await readSave(file)).profile;
  };
  assert.equal(await write('renamed', 'prepare-1.20-to-1.21'), 'prepare-1.20-to-1.21');
  assert.equal(await write('Bob_prepared_for_1.21'), 'prepare-1.20-to-1.21');
  assert.equal(await write('Bob_repaired_1.21'), 'repair-1.21');
  assert.equal(await write('Bob'), null);
});
test('only a new game serves as a reference', () => {
  const entry = { readable: true, profile: null, date: '1066.9.15', version: '1.21.2' };
  assert.ok(isReference(entry, '1.21') && !isReference(entry, '1.20.0.3'));
  assert.ok(!isReference({ ...entry, date: '1100.1.1' }, '1.21') && !isReference({ ...entry, profile: 'repair-1.21' }, '1.21'));
  // The shipped 1.20.0.3 game is two days old. No other version gets that allowance.
  assert.ok(isReference({ ...entry, date: '1066.9.17', version: '1.20.0.3' }, '1.20.0.3') && !isReference({ ...entry, date: '1066.9.17' }, '1.21'));
});
test('the app ships a reference for every step', async () => {
  const saves = await listSaves(path.join(__dirname, '../reference-saves'));
  for (const wanted of ['1.19.0.6', '1.20.0.3', '1.21']) {
    const found = saves.find(s => isReference(s, wanted));
    assert.ok(found && found.mods === 0, wanted);
  }
});
test('new names drop our earlier suffixes and avoid saves and leftover reports', async () => {
  const root = await folder();
  const next = async (stem, suffix) => path.basename(await freeName(root, stem, suffix));
  assert.equal(await next('My run_updated_to_1.20.0.3', '_prepared_for_1.21'), 'My run_prepared_for_1.21.ck3');
  assert.equal(await next('My run 1.20_prepared_for_1.21 (2)', '_converted_to_1.21'), 'My run 1.20_converted_to_1.21.ck3');
  await fs.writeFile(path.join(root, 'A_prepared_for_1.21.ck3'), '');
  await fs.writeFile(path.join(root, 'A_prepared_for_1.21 (2).ck3.conversion.json'), '');
  assert.equal(await next('A', '_prepared_for_1.21'), 'A_prepared_for_1.21 (3).ck3');
});
