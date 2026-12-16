const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { inspectSave, updateSave } = require('../index.cjs');
const base = path.join(__dirname, '../test-output');
fs.mkdirSync(base, { recursive: true });
const folder = fs.mkdtempSync(path.join(base, 'update-'));
const PREPARE = 'prepare-1.20-to-1.21', REPAIR = 'repair-1.21';
let serial = 0;

const game = path.join(folder, 'game');
for (const [name, text] of Object.entries({
  'buildings/castle.txt': 'castle_01 = {\n\tnext_building = castle_02\n}\ncastle_02 = {\n}\n',
  'buildings/village.txt': 'pb_villages_01 = {\n\tbuilding_slots_for_host_district = 2\n}\nfarming_fields_1 = {\n\tcan_construct = { has_holding_type = castle_holding }\n}\n',
  'buildings/wonder.txt': 'danevirke_01 = {\n}\n',
  'districts/holding_districts.txt': 'castle_district = {\n\tprimary_building = castle_01\n}\n',
  'districts/regular_districts.txt': 'villages_district = {\n\tprimary_building = pb_villages_01\n\tbuildings = { farming_fields_1 }\n}\n',
  'districts/special_districts.txt': 'danevirke_01_district = {\n\tprimary_building = danevirke_01\n}\n',
  'landed_titles/titles.txt': 'c_home = {\n\tb_home = {\n\t\tprovince = 1\n\t}\n}\nc_away = {\n\tb_away = {\n\t\tprovince = 2\n\t}\n}\n',
  'governments/governments.txt': 'feudal_government = {\n}\n',
  'genes/01_genes.txt': 'morph_genes = {\n\tnose = {\n\t\tsmall = { index = 0 }\n\t\tbig = { index = 1 }\n\t}\n}\n',
  'roads/road_types/roads.txt': '# roads\nroad_a = {\n}\n',
  'culture/innovations/innovations.txt': 'innovation_heavy_plow = {\n\tculture_era = culture_era_tribal\n}\n'
})) {
  const file = path.join(game, 'common', name);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
}
function save(version, body, date = '1066.9.15') {
  const meta = `meta_data={\n\tversion="${version}"\n\tmeta_date=${date}\n}\n`;
  const file = path.join(folder, `input-${++serial}.ck3`);
  fs.writeFileSync(file, `SAV0100abcdef12${Buffer.byteLength(meta).toString(16).padStart(8, '0')}\n${meta}${body}`);
  return file;
}
const titles = (holder) => `landed_titles={\n\tlanded_titles={\n\t\t1={\n\tkey="c_home"\n\tholder=${holder}\n}\n\t\t2={\n\tkey="b_home"\n\tholder=${holder}\n\tde_jure_liege=1\n\tcapital_barony=yes\n}\n\t}\n}\n`;
const people = `currently_played_characters={ 10 }\nliving={\n10={\n\tfirst_name="Ada"\n\tculture=5\n\talive_data={\n\t\tdecision_cooldowns={\n\t\t\t=978.3.5\n\t\t\t=979.4.5\n\t\t\tkept_decision=980.1.1\n\t\t}\n\t}\n\tlanded_data={\n\t\tdomain={ 1 2 }\n\t\tgovernment=feudal_government\n\t}\n}\n11={\n\tfirst_name="Bo"\n\tculture=5\n\talive_data={\n\t}\n}\n}\n`;
const cultures = (innovation) => `culture_manager={\n\tcultures={\n\t\t5={\n\t\t\tculture_template="norse"\n\t\t\tculture_innovation={ {\n\t\t\t\t\ttype=${innovation}\n\t\t\t\t\tprogress=100\n\t\t\t\t}\n }\n\t\t}\n\t}\n}\n`;
const counties = (culture) => `county_manager={\n\tcounties={\n\t\tc_home={\n\t\t\tculture=${culture}\n\t\t}\n\t}\n}\n`;
const roads = 'roads={\n\tdatabase={\n\t\t1={\n\t\t\ttype=road_a\n\t\t\ttrade_routes={ 4 }\n\t\t\ttier=1\n\t\t}\n\t\t2={\n\t\t\ttype=road_unknown\n\t\t}\n\t}\n}\n';
const oldHolding = 'provinces={\n\t1={\n\t\tholding={\n\t\t\ttype="castle_holding"\n\t\t\tbuildings={ {\n\t\t\t\t\ttype="castle_02"\n\t\t\t\t}\n {\n\t\t\t\t\ttype="cereal_fields_01"\n\t\t\t\t}\n {\n\t\t\t\t\ttype="guild_halls_01"\n\t\t\t\t}\n }\n\t\t\tspecial_building={\n\t\t\t\ttype="danevirke_01"\n\t\t\t}\n\t\t}\n\t\tfort_level=1\n\t}\n}\n';
const old = oldHolding + titles(10) + people + cultures('innovation_development_01') + counties(5);
const converted = 'provinces={\n\t1={\n\t\tholding={\n\t\t\ttype=castle_holding\n\t\t\tholding_district=1\n\t\t\tdistricts={ 4294967295 4294967295 }\n\t\t}\n\t\tprovince_size_value=100\n\t\tprovince_size_level=1\n\t}\n}\nbuildings={\n\tdatabase={\n\t\t1={\n\t\t\ttype=castle_01\n\t\t}\n\t}\n}\ndistricts={\n\tdatabase={\n\t\t1={\n\t\t\tbuildings={ 1 }\n\t\t\ttype=castle_district\n\t\t\towner=1\n\t\t}\n\t}\n}\nroads={\n\tdatabase={\n\t}\n}\n';
const reference = () => save('1.21.2', converted.replace('size_value=100', 'size_value=300').replace('size_level=1', 'size_level=3').replace(/roads=\{[^]*$/, '') + cultures('innovation_heavy_plow') + counties(5) + roads);
async function run(mode, input, witness, ref = reference(), user, keepMods) {
  const output = path.join(folder, `output-${++serial}.ck3`);
  const before = fs.readFileSync(input);
  const info = await inspectSave(input);
  const result = await updateSave(input, output, info.gamestateSha256, mode, ref, game, witness, user, keepMods).catch(error => {
    assert.equal(fs.existsSync(output), false);
    throw error;
  });
  assert.deepEqual(fs.readFileSync(input), before);
  return { text: fs.readFileSync(output, 'utf8'), result, edited: Object.fromEntries(result.rules.map(r => [r.id, r.edited])) };
}

test('preparing a 1.20 save writes what the 1.21 conversion drops', async () => {
  const { text, result, edited } = await run(PREPARE, save('1.20.1.1', old));
  assert.deepEqual(edited, { R19: 0, mods: 0, R53: 1, R33: 1, R34: 1, R41: 1, R48: 0 });
  assert.match(text, /version="1\.20\.1\.1"/);
  assert.ok(text.includes('special_district=1\n\t\t\tspecial_district_type=danevirke_01_district'));
  assert.ok(text.includes('districts={ 2 4294967295 }'));
  assert.ok(text.includes('buildings={ 2 3 }\n\t\t\ttype=villages_district\n\t\t\towner=1'));
  assert.ok(text.includes('3={\n\t\t\ttype=farming_fields_1'));
  assert.ok(text.includes('type=innovation_prosperity_01') && !text.includes('innovation_development'));
  assert.ok(text.includes('type=road_a') && !text.includes('road_unknown') && !text.includes('trade_routes'));
  assert.ok(result.rules.find(r => r.id === 'R41').notes.some(n => n.includes('guild_halls')));
  assert.equal(result.outputVerified, true);
});
test('repairing a converted save restores it from the 1.20 save and the reference', async () => {
  const input = save('1.21.2', converted + titles(11) + people + cultures('innovation_prosperity_01') + counties(4294967295));
  const { text, edited } = await run(REPAIR, input, save('1.20.1.1', old));
  assert.deepEqual(edited, { R35: 1, R36: 1, R37: 1, R38: 0, R39: 2, R40: 1, R47: 1, R44: 1, R45: 0, R46: 0, R42: 1, R51: 0, R52: 1, R55: 1 });
  assert.ok(text.includes('1={\n\t\t\ttype=castle_02\n'));
  assert.ok(text.includes('key="b_home"\n\tholder=10'));
  assert.ok(text.includes('province_size_value=300\n\t\tprovince_size_level=3'));
  assert.ok(text.includes('decision_cooldowns={\n\t\t\tkept_decision=980.1.1\n'));
  assert.ok(text.includes('claim={ {\n\t\t\t\ttitle=1\n\t\t\t\tpressed=yes\n'));
  assert.ok(text.includes('1={\n\tclaim={ 10 }\n\tkey="c_home"'));
  assert.ok(text.includes('c_home={\n\t\t\tculture=5'));
  assert.ok(text.includes('type=innovation_heavy_plow'));
});
test('wrong versions, dates, folders and changed saves are refused', async () => {
  const input = save('1.20.1.1', old), later = save('1.21.2', converted + titles(10) + people + cultures('innovation_heavy_plow') + counties(5), '1066.9.16');
  await assert.rejects(run(PREPARE, later), /must be a CK3 1\.20 save/);
  await assert.rejects(run(REPAIR, input, input), /must be a CK3 1\.21 save/);
  await assert.rejects(run(PREPARE, input, undefined, input), /reference must be a CK3 1\.21 save/);
  await assert.rejects(run(REPAIR, later), /is required/);
  await assert.rejects(run(REPAIR, later, input), /dated 1066\.9\.15 and the 1\.21 save 1066\.9\.16/);
  const out = path.join(folder, 'never.ck3'), info = await inspectSave(input);
  await assert.rejects(updateSave(input, out, info.gamestateSha256, PREPARE, reference(), folder), /CK3 folder/);
  await assert.rejects(updateSave(input, out, '0'.repeat(64), PREPARE, reference(), game), /changed since inspection/);
  await assert.rejects(updateSave(input, out, info.gamestateSha256, 'other', reference(), game), /Unknown conversion profile/);
  await assert.rejects(updateSave(input, input, info.gamestateSha256, PREPARE, reference(), game));
  assert.equal(fs.existsSync(out), false);
});
test('faces follow their genes from the mods the save used to the mods the launcher turns on', async () => {
  // The mod puts its own gene in front of the game's and reorders its templates.
  const user = path.join(folder, 'user'), mod = path.join(user, 'mod/faces');
  fs.mkdirSync(path.join(mod, 'common/genes'), { recursive: true });
  fs.writeFileSync(path.join(mod, 'descriptor.mod'), 'name="Face Mod"\n');
  fs.writeFileSync(path.join(user, 'mod/faces.mod'), 'name="Face Mod"\npath="mod/faces"\n');
  fs.writeFileSync(path.join(mod, 'common/genes/00_extra.txt'), 'morph_genes = { scar = { none = { index = 0 } long = { index = 1 } } }');
  fs.writeFileSync(path.join(mod, 'common/genes/01_genes.txt'), 'morph_genes = { nose = { big = { index = 0 } small = { index = 1 } } }');
  const face = (...bytes) => `dna="${Buffer.from(bytes).toString('base64')}"`;
  const modded = face(1, 50, 0, 60, 0, 70, 1, 80);
  const campaign = save('1.20.1.1', old.replace('first_name="Ada"', `first_name="Ada"\n\t${modded}`)
    .replace('first_name="Bo"', `first_name="Bo"\n\t${face(0, 1)}`));
  const text = fs.readFileSync(campaign, 'utf8').replace('\tmeta_date', '\tmods={ "mod/faces.mod" }\n\tmeta_date');
  const body = text.slice(text.indexOf('\n') + 1), meta = body.indexOf('\n}\n') + 3;
  fs.writeFileSync(campaign, `SAV0100abcdef12${meta.toString(16).padStart(8, '0')}\n${body}`);

  const launcher = mods => fs.writeFileSync(path.join(user, 'dlc_load.json'), JSON.stringify({ enabled_mods: mods, disabled_dlcs: [] }));
  launcher([]);
  const off = await run(PREPARE, campaign, undefined, undefined, user, true), faces = off.result.rules.find(r => r.id === 'R19');
  assert.ok(off.text.includes(face(1, 70, 0, 80)) && !off.text.includes(modded));
  assert.deepEqual([faces.edited, faces.left], [1, 1]);
  assert.ok(faces.notes.some(n => n.includes('need Face Mod, which is off in the CK3 launcher')));
  launcher(['mod/faces.mod']);
  const on = await run(PREPARE, campaign, undefined, undefined, user, true);
  assert.ok(on.text.includes(modded) && on.text.includes('mod/faces.mod'));
  assert.equal(on.edited.R19, 0);

  // Without mods, the launcher no longer matters and the save forgets them, in its header too.
  const without = await run(PREPARE, campaign, undefined, undefined, user);
  assert.ok(without.text.includes(face(1, 70, 0, 80)) && !without.text.includes('mod/faces.mod'));
  assert.deepEqual([without.edited.R19, without.edited.mods], [1, 1]);
  assert.ok(without.result.rules.find(r => r.id === 'R19').notes.some(n => n.startsWith('Turn off Face Mod in the CK3 launcher')));
  const header = without.text.slice(0, without.text.indexOf('\n')), rest = without.text.slice(header.length + 1);
  assert.equal(rest.slice(0, parseInt(header.slice(-8), 16)), rest.slice(0, rest.indexOf('\n}\n') + 3));
});
