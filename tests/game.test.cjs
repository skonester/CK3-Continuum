const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { inspectFolder, libraries, findGame, savedFolder, saveFolder } = require('../electron/game.cjs');
const { supportedSourceVersion, supportedReference, targetVersion, reportFor, PREPARE, REPAIR } = require('../electron/conversion.cjs');

test('the CK3 folder is found by its own files, and 1.21 is preferred', async () => {
  const base = path.join(__dirname, '../test-output');
  await fs.mkdir(base, { recursive: true });
  const root = await fs.mkdtemp(path.join(base, 'game-'));
  const install = async (name, version) => {
    const folder = path.join(root, name);
    await fs.mkdir(path.join(folder, 'game/common'), { recursive: true });
    await fs.mkdir(path.join(folder, 'launcher'));
    await fs.writeFile(path.join(folder, 'launcher/launcher-settings.json'), JSON.stringify({ rawVersion: version }));
    return folder;
  };
  const old = await install('old', '1.20.1.2'), current = await install('current', '1.21.2');
  assert.equal(await inspectFolder(root), null);
  assert.equal(await inspectFolder(null), null);
  assert.equal((await inspectFolder(path.join(current, 'game'))).folder, current);
  assert.equal((await findGame(null, async () => [old, current])).version, '1.21.2');
  assert.deepEqual([(await findGame(old, async () => [])).supported, await findGame(null, async () => [root])], [false, null]);
  const setting = path.join(root, 'game-folder.json');
  assert.equal(await savedFolder(setting), null);
  await saveFolder(setting, current);
  assert.equal(await savedFolder(setting), current);
});
test('Steam library paths are unescaped', () => {
  assert.deepEqual(libraries('"0"\n{\n\t"path"\t\t"D:\\\\Steam Games"\n\t"label"\t""\n}'), ['D:\\Steam Games']);
});
test('1.21 steps guard their versions and explain what is left', () => {
  for (const v of ['1.19.0.6', '1.21.2', '1.2', '']) assert.equal(supportedSourceVersion(v, PREPARE), false);
  assert.ok(supportedSourceVersion('1.20.1.1', PREPARE) && supportedSourceVersion('1.21.2', REPAIR));
  assert.equal(supportedSourceVersion('1.20.1.1', REPAIR), false);
  assert.ok(supportedReference('1.21.2', PREPARE) && !supportedReference('1.20.1.1', PREPARE));
  assert.equal(targetVersion(REPAIR), '1.21');
  const report = reportFor({ profile: PREPARE, rules: [{ id: 'R34', name: 'Roads', edited: 7 }, { id: 'R48', name: 'None', edited: 0 }], compatibilityAfter: { errorCount: 0 } }, 'a.ck3', 'b.ck3');
  assert.deepEqual(report.counts, { Roads: 7 });
  assert.equal(report.engineTested, false);
  assert.match(report.warnings[0], /Not finished yet/);
});
