// Runs the bundled ck3-save-updater title rules, so it needs `npm run python` first.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { inflateRawSync } = require('node:zlib');
const native = require('../native/index.cjs');
const { prepare } = require('../electron/titles.cjs');
const { PREPARE, reportFor } = require('../electron/conversion.cjs');
const base = path.join(__dirname, '../test-output');
fs.mkdirSync(base, { recursive: true });
const folder = fs.mkdtempSync(path.join(base, 'titles-'));
const updaterPath = path.join(__dirname, '../updater');

const game = path.join(folder, 'game');
// 1.21 as the test has it: b_dassel is b_corvey, and c_hildesheim has a duchy of its own.
const files = {
  'common/landed_titles/titles.txt': 'k_saxony = {\n d_ostfalen = { c_goslar = { b_goslar = { province = 1 } } }\n d_hildesheim = { c_hildesheim = { b_hildesheim = { province = 2913 } b_homburg = { province = 2912 } b_corvey = { province = 2911 } } }\n}\n',
  'common/buildings/castle.txt': 'castle_01 = {\n}\n',
  'common/districts/holding_districts.txt': 'castle_district = {\n\tprimary_building = castle_01\n}\n', 'common/governments/governments.txt': 'feudal_government = {\n}\n'
};
for (const [name, text] of Object.entries(files)) {
  fs.mkdirSync(path.dirname(path.join(game, name)), { recursive: true });
  fs.writeFileSync(path.join(game, name), text);
}
function save(name, version, body) {
  const meta = `meta_data={\n\tversion="${version}"\n\tmeta_date=1200.1.1\n}\n`;
  const file = path.join(folder, name + '.ck3');
  fs.writeFileSync(file, `SAV0100abcdef12${Buffer.byteLength(meta).toString(16).padStart(8, '0')}\n${meta}${body}`);
  return file;
}
const title = (id, key, lines) => `${id}={\n\tkey=${key}\n${lines.map(l => `\t${l}\n`).join('')}}\n`;
const world = (titles, coats) => `date=1200.1.1\nlanded_titles={\n\tlanded_titles={\n${titles.join('')}\t}\n}\ncoat_of_arms={\n\tcoat_of_arms_manager_name_map={\n${coats.map(([id, key]) => `\t\t${key}=${id}\n`).join('')}\t}\n\tcoat_of_arms_manager_database={\n${coats.map(([id]) => `\t\t${id}={\n\t\t\tpattern="a.dds"\n\t\t}\n`).join('')}\t}\n\tnext_id=9\n}\n`;
const people = 'currently_played_characters={ 10 }\nliving={\n10={\n\tfirst_name="Ada"\n\tlanded_data={\n\t\tdomain={ 1 2 3 4 5 }\n\t\trealm_capital=3\n\t}\n}\n}\ncounty_manager={\n\tcounties={\n\t\tc_hildesheim={\n\t\t\tdevelopment=5\n\t\t}\n\t}\n}\n';
const old = world([
  title(0, 'k_saxony', ['de_jure_vassals={ 1 }']), title(1, 'd_ostfalen', ['holder=10', 'de_jure_liege=0', 'de_jure_vassals={ 2 }']),
  title(2, 'c_hildesheim', ['holder=10', 'de_facto_liege=1', 'de_jure_liege=1', 'de_jure_vassals={ 3 4 5 }']),
  title(3, 'b_hildesheim', ['holder=10', 'de_facto_liege=2', 'de_jure_liege=2', 'capital_barony=yes']),
  title(4, 'b_homburg', ['holder=10', 'de_facto_liege=2', 'de_jure_liege=2']),
  title(5, 'b_dassel', ['holder=10', 'de_facto_liege=2', 'de_jure_liege=2'])
], [[1, 'c_hildesheim']]) + people;
const reference = () => save('reference', '1.21.2', world([
  title(0, 'k_saxony', ['de_jure_vassals={ 7 }']),
  title(7, 'd_hildesheim', ['holder=99', 'de_jure_liege=0', 'de_jure_vassals={ 8 }', 'date=1066.1.1', 'heir={ 98 }', 'capital=8', 'coat_of_arms_id=3']),
  title(8, 'c_hildesheim', ['holder=99', 'de_jure_liege=7'])
], [[3, 'd_hildesheim']]) + 'living={\n99={\n\tfirst_name="Cas"\n}\n}\n');
async function run(name, body) {
  const filePath = save(name, '1.20.1.1', body), outputPath = path.join(folder, name + '-out.ck3');
  const before = fs.readFileSync(filePath);
  const { gamestateSha256: expected } = await native.inspectSave(filePath);
  const data = { mode: PREPARE, filePath, outputPath, expected, referencePath: reference(), gameDir: game, updaterPath, keepMods: true };
  const result = await prepare(native, data);
  assert.deepEqual(fs.readFileSync(filePath), before);
  const zip = fs.readFileSync(outputPath), at = zip.indexOf('PK\x03\x04');
  const text = inflateRawSync(zip.subarray(at + 30 + zip.readUInt16LE(at + 26) + zip.readUInt16LE(at + 28))).toString();
  return { data, result, text };
}

test('a 1.20 save gets the titles of the 1.21 map, held by its own people', async () => {
  const { data, result, text } = await run('campaign', old);
  const rules = Object.fromEntries(result.rules.map(r => [r.id, r]));
  assert.deepEqual(result.rules.slice(0, 3).map(r => [r.id, r.left]), [['R54', 0], ['R50', 0], ['R56', 0]]);
  assert.ok(result.rules.some(r => r.id === 'R41'));
  assert.ok(rules.R54.notes.includes('b_dassel is now b_corvey'));
  assert.ok(rules.R50.notes.includes('New duchies: d_hildesheim'));
  assert.match(text, /5=\{\n\tkey=b_corvey\n\tholder=10\n/);
  const duchy = /\n\d+=\{\n\tkey=d_hildesheim\n[^]*?\n\}/.exec(text)[0];
  assert.match(duchy, /\tholder=10\n/);
  assert.match(duchy, /\tdate=1200\.1\.1\n/);
  assert.match(duchy, /\their=\{ \}/);
  assert.doesNotMatch(text, /Cas/);
  assert.equal(result.sourceGamestateSha256, data.expected);
  await assert.rejects(prepare(native, { ...data, outputPath: data.outputPath + '2.ck3', expected: 'other' }), /changed since/);
});
test('titles our earlier steps wrote without indentation are not added a second time', async () => {
  // Reads "}" and "{" inside text as text, and leaves a duchy the save already has alone.
  const have = old.replace('de_jure_vassals={ 1 }', 'de_jure_vassals={ 1 6 }')
    .replace('5={\n\tkey=b_dassel', '6={\nkey=d_hildesheim\nde_jure_liege=0\nholder=10\ndate=1200.1.1\ntitle_name_data={\nname="Hild } {"\n}\ntreasury={}\n}\n5={\n\tkey=b_dassel');
  const { text } = await run('unindented', have);
  assert.equal(text.match(/key=d_hildesheim\n/g).length, 1);
  assert.match(text, /\n6=\{\n\tkey=d_hildesheim\n[^]*?\n\ttitle_name_data=\{\n\t\tname="Hild \} \{"\n\t\}\n\ttreasury=\{\}\n\tde_jure_vassals=\{ 2 \}\n\}/);
});
test('a save the title rules cannot read is converted without them, and says so', async () => {
  const { result } = await run('odd', old.replace('landed_titles={\n\tlanded_titles={', 'landed_titles={\n\tsomething_else={'));
  assert.ok(result.rules.some(r => r.left === 1 && r.notes[0].startsWith('Skipped: ')) || result.rules[0].edited === 0);
  const warned = reportFor({ ...result, rules: [{ id: 'R50', name: 'New duchies and counties', edited: 0, left: 1, notes: ['Skipped: x'] }] }, 'a', 'b').warnings;
  assert.ok(warned.some(w => w.includes('New duchies and counties could not be updated')));
});
