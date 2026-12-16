// Drives the real app through a whole conversion, in a throwaway Documents folder.
import { _electron as electron, expect } from '@playwright/test';
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(fileURLToPath(new URL('..', import.meta.url)));
const appVersion = JSON.parse(await readFile(path.join(root, 'package.json'), 'utf8')).version;
const packaged = Boolean(process.env.CONTINUUM_EXE);
const out = path.join(root, 'test-output');
await mkdir(out, { recursive: true });
const home = await mkdtemp(path.join(out, 'desktop-'));
const folder = path.join(home, 'Paradox Interactive/Crusader Kings III/save games');
await mkdir(folder, { recursive: true });
const file = name => path.join(folder, name + '.ck3');

function fixture(version, date = '1243.5.10', player = 'Bárbara', mods = '') {
  const meta = `meta_data={ version="${version}" meta_player_name="${player}" meta_title_name="A test realm" meta_date=${date} save_game_version=15 portraits_version=5 meta_coat_of_arms={ pattern="pattern_solid.dds" color1=green color2=yellow colored_emblem={ color1=white } }${mods} }\n`;
  return Buffer.from('SAV010000000000' + Buffer.byteLength(meta).toString(16).padStart(8, '0') + '\n' + meta + 'provinces={ 1={} 2={} }\ntriggered_event={}\ntriggered_event={}\nliving={ 10={} }\nreligion={ religions={ 0={ template=christianity_religion } } faiths={ 11={ template=orthodox } } }\nlanded_titles={ landed_titles={ 1184={ key=e_byzantium name="Test realm" holder=10 } } }\n');
}
const hash = async name => createHash('sha256').update(await readFile(file(name))).digest('hex');
await writeFile(file('Old campaign'), fixture('1.16.1'));
const original = await hash('Old campaign');

// The 1.21 steps need an installed CK3. Its version files are enough here.
const game = path.join(home, 'game');
await mkdir(path.join(game, 'game/common'), { recursive: true });
await mkdir(path.join(game, 'launcher'));
await writeFile(path.join(game, 'launcher/launcher-settings.json'), JSON.stringify({ rawVersion: '1.21.2' }));
await writeFile(path.join(home, 'game-folder.json'), JSON.stringify({ folder: game }));

// Conversions between real worlds are covered by the native tests. Here they are replaced by a
// fixture of the next version; inspecting, checking and the structural conversion stay native.
const worker = path.join(home, 'worker.cjs');
await writeFile(worker, `
const fs = require('node:fs');
const fixtures = ${JSON.stringify(Object.fromEntries([
    ['experimental-random-regions-1.16.1-to-1.19.0.6', '1.19.0.6'], ['experimental-1.19.0.6-to-1.20.0.3', '1.20.0.3'],
    ['prepare-1.20-to-1.21', '1.20.0.3'], ['repair-1.21', '1.21.2']
  ].map(([mode, version]) => [mode, fixture(version).toString('base64')])))};
process.parentPort.once('message', ({ data }) => {
  const reply = value => process.parentPort.postMessage({ ok: true, value });
  const native = require(data.nativePath);
  const fail = error => process.parentPort.postMessage({ ok: false, error: error.message });
  if (fixtures[data.mode]) {
    fs.appendFileSync(${JSON.stringify(path.join(home, 'requests.jsonl'))}, JSON.stringify(data) + '\\n');
    fs.writeFileSync(data.outputPath, Buffer.from(fixtures[data.mode], 'base64'), { flag: 'wx' });
    reply({ profile: data.mode, rules: [{ id: 'T', name: 'Test rule', edited: 3 }], outputBytes: 1, outputSha256: '', compatibilityAfter: { errorCount: 0 } });
  } else if (data.operation === 'convert') native.writeCandidate(data.filePath, data.outputPath, data.expected, data.mode, data.referencePath || undefined).then(reply, fail);
  else if (data.operation === 'lint') native.lintSave(data.filePath, data.expected).then(reply, fail);
  else native.inspectSave(data.filePath).then(reply, fail);
});
`);
const stuck = path.join(home, 'stuck.cjs');
await writeFile(stuck, 'process.parentPort.on("message", () => { setInterval(() => {}, 1000); });');

const env = { ...process.env, CK3_SMOKE: '1' };
delete env.ELECTRON_RUN_AS_NODE;
delete env.CONTINUUM_DEV;
const desktop = await electron.launch({ ...(packaged ? { executablePath: process.env.CONTINUUM_EXE, args: [] } : { args: [root] }), env, timeout: 30_000 });
const errors = [];
try {
  const page = await desktop.firstWindow();
  page.on('pageerror', error => errors.push(error.message));
  const shot = name => packaged ? undefined : page.screenshot({ path: path.join(out, name + '.png') });
  const refresh = () => page.evaluate(() => window.dispatchEvent(new Event('focus')));
  const row = name => page.getByTestId('save').filter({ hasText: name });
  const home_ = async () => { await page.getByTestId('back').click(); await expect(page.getByTestId('browse')).toBeVisible(); };
  const choose = selected => desktop.evaluate(({ dialog }, value) => { dialog.showOpenDialog = async () => ({ canceled: false, filePaths: [value] }); }, selected);
  const useWorker = script => desktop.evaluate(({ utilityProcess }, value) => {
    globalThis.realFork ??= utilityProcess.fork;
    utilityProcess.fork = (_module, args, options) => globalThis.realFork.call(utilityProcess, value, args, options);
  }, script);

  await expect(page.getByRole('heading', { name: 'Bring an old campaign to CK3 1.21' })).toBeVisible();
  await expect(page.getByTestId('about')).toContainText(`v${appVersion}`);
  await desktop.evaluate(({ app, BrowserWindow }, folder) => {
    app.setPath('documents', folder);
    app.setPath('userData', folder);
    const window = BrowserWindow.getAllWindows()[0];
    window.webContents.setBackgroundThrottling(false);
    window.hide();
  }, home);
  await useWorker(worker);

  // The window has no Node access and can only use files it was given.
  expect(await page.evaluate(() => ({ node: typeof window.require, process: typeof window.process, bridge: typeof window.continuum?.convert })))
    .toEqual({ node: 'undefined', process: 'undefined', bridge: 'function' });
  expect((await page.evaluate(() => window.continuum.inspect('C:/Windows/win.ini'))).ok).toBe(false);
  expect((await page.evaluate(() => window.continuum.bundledReferences())).value).toEqual(expect.arrayContaining(['1.19.0.6', '1.21']));

  await refresh();
  await expect(row('Old campaign')).toContainText('Can be converted');
  await expect(row('Old campaign')).toContainText('A test realm, 10 May 1243');
  await shot('01-saves');

  // The details window: problems, sections, report and test copies, all with the native code.
  await row('Old campaign').click();
  await expect(page.getByTestId('source-version')).toHaveText('1.16.1');
  await page.getByTestId('details').click();
  await page.getByTestId('check').click();
  await expect(page.getByTestId('audit')).toContainText('errors', { timeout: 30_000 });
  await page.getByRole('searchbox', { name: 'Filter sections' }).fill('provinces');
  await expect(page.locator('tbody tr')).toHaveCount(1);
  const reportFile = path.join(home, 'report.json');
  await desktop.evaluate(({ dialog }, filePath) => { dialog.showSaveDialog = async () => ({ canceled: false, filePath }); }, reportFile);
  await page.getByTestId('export').click();
  await expect(page.getByRole('dialog').getByText('Report saved as report.json')).toBeVisible();
  const report = JSON.parse(await readFile(reportFile, 'utf8'));
  expect([report.conversionPerformed, report.saves.source.name, report.saves.source.compatibility.engineTested]).toEqual([false, 'Old campaign.ck3', false]);
  await page.getByTestId('export').click();
  await expect(page.getByRole('dialog').getByRole('alert')).toContainText('already exists');
  await page.getByTestId('copy-structure').click();
  await expect(page.getByRole('dialog').getByText('Saved Old campaign_updated_to_1.19.0.6.ck3')).toBeVisible({ timeout: 30_000 });
  const copied = JSON.parse(await readFile(file('Old campaign_updated_to_1.19.0.6') + '.conversion.json', 'utf8'));
  expect([copied.outputVerified, copied.unchangedSpansVerified, copied.engineTested, copied.counts['version-label']]).toEqual([true, true, false, 1]);
  await page.getByRole('button', { name: 'Close' }).click();
  await rm(file('Old campaign_updated_to_1.19.0.6'));
  await rm(file('Old campaign_updated_to_1.19.0.6') + '.conversion.json');

  // Cancelling leaves nothing behind.
  const before = await readdir(folder);
  await useWorker(stuck);
  await page.getByTestId('run').click();
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.getByText('Cancelled. Nothing was saved.')).toBeVisible();
  expect(await readdir(folder)).toEqual(before);
  await useWorker(worker);

  // 1.16 to 1.19, then a pause for the one reference save the app can't ship.
  await page.getByTestId('run').click();
  await expect(page.getByTestId('need-reference')).toBeVisible({ timeout: 30_000 });
  await choose(file('Old campaign'));
  await page.getByTestId('pick-reference').click();
  await expect(page.getByRole('alert')).toContainText('exactly 1.20.0.3');
  await shot('02-needs-new-game');
  await writeFile(file('New game'), fixture('1.20.0.3', '1066.9.15', 'Murchad'));

  // It notices the new game, then updates and prepares in one go.
  await page.getByTestId('run').click({ timeout: 10_000 });
  await expect(page.getByText('Waiting for your new save')).toBeVisible({ timeout: 30_000 });
  await expect(page.getByTestId('step-play')).toContainText('Old campaign_prepared_for_1.21');
  await shot('03-your-turn');

  // Saving too late is caught. The right save is found, also after leaving and coming back.
  await writeFile(file('Too late'), fixture('1.21.2', '1243.5.11'));
  await expect(page.getByText('different in-game day')).toBeVisible({ timeout: 10_000 });
  await rm(file('Too late'));
  await home_();
  await expect(row('Old campaign_prepared_for_1.21')).toContainText('Load it in CK3 next');
  await writeFile(file('From CK3'), fixture('1.21.2'));
  await refresh();
  await expect(row('Old campaign_prepared_for_1.21')).toContainText('Ready to finish');
  await row('Old campaign_prepared_for_1.21').click();
  await expect(page.getByTestId('found')).toContainText('From CK3');
  await page.getByTestId('run').click();
  await expect(page.getByTestId('result')).toContainText('Old campaign_converted_to_1.21', { timeout: 30_000 });
  await shot('04-done');

  // Every step got the right files.
  const requests = (await readFile(path.join(home, 'requests.jsonl'), 'utf8')).trim().split('\n').map(line => JSON.parse(line));
  const name = value => value && path.basename(value, '.ck3');
  expect(requests.map(r => [name(r.filePath), name(r.referencePath), name(r.witnessPath)])).toEqual([
    ['Old campaign', 'Petty_King_Murchad_of_Munster_1.19.0.6', undefined],
    ['Old campaign_updated_to_1.19.0.6', 'New game', undefined],
    ['Old campaign_updated_to_1.20.0.3', 'Petty_King_Murchad_of_Munster_1_21_2', undefined],
    ['From CK3', 'Petty_King_Murchad_of_Munster_1_21_2', 'Old campaign_prepared_for_1.21']
  ]);
  expect(requests.at(-1).gameDir).toBe(path.join(game, 'game'));
  expect((await readdir(folder)).filter(n => n.startsWith('.'))).toEqual([]);

  // A campaign with mods is asked about them, and goes without them unless the player says so.
  await home_();
  for (const [title, keep] of [['Modded one', false], ['Modded two', true]]) {
    await writeFile(file(title), fixture('1.20.1.1', '1300.1.1', 'Ana', '\n\tmods={ "mod/a.mod" "mod/b.mod" }\n'));
    await refresh();
    await row(title).click();
    await expect(page.getByTestId('mods')).toContainText('This campaign used 2 mods');
    await expect(page.getByRole('radio', { name: 'Play without them' })).toBeChecked();
    if (keep) await page.getByRole('radio', { name: 'Keep using mods' }).check();
    else await shot('05-mods');
    await page.getByTestId('run').click();
    await expect(page.getByText('Waiting for your new save')).toBeVisible({ timeout: 30_000 });
    const last = JSON.parse((await readFile(path.join(home, 'requests.jsonl'), 'utf8')).trim().split('\n').at(-1));
    expect([name(last.filePath), last.keepMods]).toEqual([title, keep]);
    await home_();
  }

  // A broken file explains itself, and the app carries on.
  await expect(row('Old campaign_converted_to_1.21')).toContainText('Converted');
  const broken = path.join(home, 'broken.ck3');
  await writeFile(broken, 'not a save');
  await choose(broken);
  await page.getByTestId('browse').click();
  await expect(page.getByTestId('blocked')).toContainText("can't be read");
  await home_();
  expect(await hash('Old campaign')).toBe(original);
  expect(errors).toEqual([]);
  await writeFile(path.join(out, 'desktop-verification.json'), JSON.stringify({ passed: true, version: appVersion, packaged, originalUnchanged: true, rendererErrors: errors }, null, 2));
  console.log('Desktop smoke passed: save list, details, cancellation, full 1.16 to 1.21 chain, wrong-day guard, resuming, mods, error recovery, original unchanged.');
} finally { await desktop.close(); }
