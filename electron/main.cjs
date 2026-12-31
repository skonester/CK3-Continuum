'use strict';
const { app, BrowserWindow, dialog, ipcMain, nativeTheme, shell, utilityProcess } = require('electron');
const path = require('node:path');
const { pathToFileURL } = require('node:url');
const fs = require('node:fs/promises');
const { buildReport, writeReport } = require('./report.cjs');
const { reportFor, commitCandidate, supportedSourceVersion, supportedReference, targetVersion, PREPARE, REPAIR, UPGRADE } = require('./conversion.cjs');
const { inspectFolder, findGame, savedFolder, saveFolder } = require('./game.cjs');
const { readSave, listSaves, isReference, freeName } = require('./saves.cjs');

const MODES = ['roundtrip', 'experimental-1.16.1-to-1.19.0.6', 'experimental-random-regions-1.16.1-to-1.19.0.6', 'experimental-1.19.0.6-to-1.20.0.3', PREPARE, REPAIR];

const smoke = !app.isPackaged && process.env.CK3_SMOKE === '1';
if (smoke) {
  const profile = path.join(__dirname, '../test-output/electron-profile');
  require('node:fs').mkdirSync(profile, { recursive: true });
  app.setPath('userData', profile);
}
app.setAppUserModelId('org.ck3continuum.prototype');
const devUrl = !app.isPackaged && process.env.CONTINUUM_DEV === '1' ? 'http://127.0.0.1:5173/' : null;
// Chromium reports the drive letter in upper case, however the app was started.
const pageUrl = devUrl || pathToFileURL(path.join(__dirname, '../dist/index.html')).href.replace(/^file:\/\/\/[a-z]:/, start => start.slice(0, -2) + start.slice(-2).toUpperCase());
let window;
let busy = false;
let job = null;
// The window can only act on files it was given: from the save folder, a dialog, or a drop.
const known = new Set();
const inspections = new Map();
const audits = new Map();

function trusted(event) {
  return window && event.sender === window.webContents &&
    event.senderFrame === window.webContents.mainFrame && event.senderFrame.url === pageUrl;
}
function handle(channel, fn) {
  ipcMain.handle(channel, async (event, ...args) => {
    if (!trusted(event)) return { ok: false, error: 'This request did not come from the application window.' };
    try { return { ok: true, value: await fn(...args) }; }
    catch (error) { return { ok: false, error: error.message || String(error), cancelled: error.code === 'CANCELLED' }; }
  });
}
function runNative(request) {
  return new Promise((resolve, reject) => {
    const resources = app.isPackaged ? process.resourcesPath : path.join(__dirname, '..');
    const nativePath = path.join(resources, 'native/index.cjs'), updaterPath = path.join(resources, 'updater');
    const child = utilityProcess.fork(path.join(__dirname, 'inspect-worker.cjs'), [], {
      serviceName: ['convert', 'update'].includes(request.operation) ? 'CK3 test conversion' : 'CK3 save inspector', stdio: 'pipe'
    });
    let settled = false;
    const finish = (error, result) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      job = null;
      child.kill();
      if (error) reject(error); else resolve(result);
    };
    const timeout = setTimeout(() => finish(new Error('The save operation timed out after ten minutes.')), 600_000);
    job = { cancel: () => finish(Object.assign(new Error('Operation cancelled.'), { code: 'CANCELLED' })) };
    child.on('spawn', () => child.postMessage({ ...request, nativePath, updaterPath }));
    child.on('message', (data) => data.ok ? finish(null, data.value) : finish(new Error(data.error)));
    child.on('error', (error) => finish(error));
    child.on('exit', (code) => finish(new Error('The save process exited unexpectedly (' + code + ').')));
    child.stdout?.on('data', () => {});
    child.stderr?.on('data', () => {});
  });
}
async function exclusive(task) {
  if (busy) throw new Error('Wait for the current operation to finish.');
  busy = true;
  try { return await task(); } finally { busy = false; }
}
const progress = (phase) => window?.webContents.send('progress', phase);
const remember = (save) => { known.add(save.path); return save; };
function givenFile(file) {
  if (typeof file !== 'string' || !known.has(file)) throw new Error('Choose the save again.');
  return file;
}
const gameFolder = () => path.join(app.getPath('documents'), 'Paradox Interactive/Crusader Kings III/save games');
async function library() {
  const folder = gameFolder();
  const found = await fs.stat(folder).then(s => s.isDirectory(), () => false);
  return { folder: found ? folder : null, saves: found ? (await listSaves(folder)).map(remember) : [] };
}
async function addSave(file) {
  if (typeof file !== 'string' || !path.isAbsolute(file) || path.extname(file).toLowerCase() !== '.ck3') throw new Error('That is not a .ck3 save file.');
  return remember(await readSave(file));
}
async function inspect(file) {
  const info = await fs.stat(file);
  if (!info.isFile() || info.size > 2 ** 31) throw new Error('Choose a regular save file no larger than 2 GiB.');
  const stamp = info.size + ':' + info.mtimeMs;
  const cached = inspections.get(file);
  if (cached?.stamp === stamp) return cached.value;
  const value = { name: path.basename(file), inspectedAt: new Date().toISOString(), inspection: await runNative({ operation: 'inspect', filePath: file }) };
  inspections.set(file, { stamp, value });
  audits.delete(file);
  return value;
}
const referenceFolder = app.isPackaged ? path.join(process.resourcesPath, 'reference-saves') : path.join(__dirname, '../reference-saves');
const bundledReference = async (wanted) => (await listSaves(referenceFolder)).find(save => isReference(save, wanted)) || null;

handle('saves:list', library);
handle('saves:drop', addSave);
handle('saves:browse', async (title) => {
  const folder = gameFolder();
  const selected = await dialog.showOpenDialog(window, {
    title: String(title || 'Choose a save'), defaultPath: folder,
    properties: ['openFile'], filters: [{ name: 'Crusader Kings III saves', extensions: ['ck3'] }]
  });
  return selected.canceled || !selected.filePaths.length ? null : addSave(selected.filePaths[0]);
});
handle('saves:reveal', (file) => { shell.showItemInFolder(givenFile(file)); });
handle('saves:inspect', (file) => exclusive(() => inspect(givenFile(file))));
handle('saves:lint', (file) => exclusive(async () => {
  const { inspection } = await inspect(givenFile(file));
  const report = await runNative({ operation: 'lint', filePath: file, expected: inspection.gamestateSha256 });
  audits.set(file, report);
  return report;
}));
handle('job:cancel', () => { if (!job) return false; job.cancel(); return true; });
/** Which target versions the app ships its own reference save for. */
handle('references:bundled', async () => {
  const wanted = ['1.19.0.6', '1.20.0.3', '1.21'];
  const found = await Promise.all(wanted.map(bundledReference));
  return wanted.filter((_, i) => found[i]);
});

const gameSetting = () => path.join(app.getPath('userData'), 'game-folder.json');
// The smoke test brings its own CK3 folder, so it runs the same with or without the game installed.
const locateGame = async () => findGame(await savedFolder(gameSetting()), smoke ? async () => [] : undefined);
const gameStatus = (game) => ({ version: game?.version || null, supported: Boolean(game?.supported), steam: /[\\/]steamapps[\\/]/i.test(game?.folder || '') });
handle('game:status', async () => gameStatus(await locateGame()));
handle('game:choose', async () => {
  const selected = await dialog.showOpenDialog(window, { title: 'Choose your Crusader Kings III folder', properties: ['openDirectory'] });
  if (selected.canceled || !selected.filePaths.length) return null;
  const game = await inspectFolder(selected.filePaths[0]);
  if (!game) throw new Error('That is not a Crusader Kings III folder. Choose the folder that contains "game" and "launcher".');
  if (!game.supported) throw new Error(`That folder has CK3 ${game.version || 'of an unknown version'}. Version 1.21 is needed.`);
  await saveFolder(gameSetting(), game.folder);
  return gameStatus(game);
});
handle('game:launch', () => shell.openExternal('steam://rungameid/1158310'));

async function outputFile(source, witness, mode) {
  const stem = (witness || source).name;
  const suffix = mode === PREPARE ? '_prepared_for_1.21' : mode === REPAIR ? '_converted_to_1.21'
    : mode === 'roundtrip' ? '_unchanged_copy' : '_updated_to_' + targetVersion(mode);
  const { folder } = await library();
  if (folder) return freeName(folder, stem, suffix);
  // No CK3 save folder on this PC, so there is no right place to guess.
  const selected = await dialog.showSaveDialog(window, {
    title: 'Where should the new save go?', defaultPath: stem + suffix + '.ck3',
    filters: [{ name: 'Crusader Kings III save', extensions: ['ck3'] }]
  });
  return selected.canceled || !selected.filePath ? null : path.resolve(selected.filePath);
}
handle('saves:convert', ({ mode, source, witness, reference, keepMods } = {}) => exclusive(async () => {
  if (!MODES.includes(mode)) throw new Error('Unknown conversion.');
  const from = await readSave(givenFile(source));
  const target = targetVersion(mode);
  const update = mode === PREPARE || mode === REPAIR;
  if (mode !== 'roundtrip' && !supportedSourceVersion(from.version, mode)) throw new Error(`This step can't use a CK3 ${from.version || 'unknown version'} save.`);

  let example = null;
  if (mode !== 'roundtrip') {
    example = reference ? await readSave(givenFile(reference)) : await bundledReference(target);
    if (!example || !supportedReference(example.version, mode)) throw new Error(`This step needs a new-game save from CK3 ${target}.`);
  }
  const before = mode === REPAIR ? await readSave(givenFile(witness)) : null;
  if (before && !/^1\.20(\.|$)/.test(before.version)) throw new Error('Choose the 1.20 save this campaign was converted from.');
  if (before && before.date !== from.date) throw new Error(`The two saves must have the same in-game date. The 1.20 save is from ${before.date}, the 1.21 save from ${from.date}. Load the prepared save again and save before unpausing.`);
  const game = update ? await locateGame() : null;
  if (update && !game?.supported) throw new Error('This step reads the game rules from your installed CK3 1.21. Choose the CK3 folder first.');

  const destination = await outputFile(from, before, mode);
  if (!destination) return null;
  progress('read');
  const { inspection } = await inspect(source);
  const parent = path.dirname(destination);
  const staging = await fs.mkdtemp(path.join(parent, '.continuum-convert-'));
  try {
    const outputPath = path.join(staging, 'candidate.ck3');
    progress('write');
    const result = await runNative({
      operation: update ? 'update' : 'convert', filePath: source, outputPath,
      expected: inspection.gamestateSha256, mode, referencePath: example?.path,
      landReferencePath: mode === UPGRADE || mode === PREPARE ? (await bundledReference(mode === UPGRADE ? '1.19.0.6' : '1.20.0.3'))?.path : undefined,
      gameDir: game?.game, witnessPath: before?.path, userDir: path.dirname(gameFolder()), keepMods: keepMods === true
    });
    const report = reportFor(result, path.basename(source), path.basename(destination));
    const summary = await commitCandidate(outputPath, destination, report);
    return { ...summary, output: remember(await readSave(destination)) };
  } finally {
    if (path.dirname(path.resolve(staging)) === path.resolve(parent) && path.basename(staging).startsWith('.continuum-convert-')) {
      await fs.rm(staging, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 }).catch(() => {});
    }
  }
}));
handle('report:export', (file) => exclusive(async () => {
  const source = { ...await inspect(givenFile(file)), compatibility: audits.get(file) };
  const result = await dialog.showSaveDialog(window, {
    title: 'Export save report', defaultPath: 'continuum-report-' + Date.now() + '.json',
    filters: [{ name: 'JSON report', extensions: ['json'] }]
  });
  if (result.canceled || !result.filePath) return null;
  await writeReport(result.filePath, buildReport({ source }, app.getVersion()));
  return path.basename(result.filePath);
}));
app.whenReady().then(async () => {
  window = new BrowserWindow({
    width: 940, height: 820, minWidth: 620, minHeight: 560,
    title: 'CK3 Continuum', backgroundColor: nativeTheme.shouldUseDarkColors ? '#1a1b1e' : '#f4f4f2', show: !smoke,
    icon: app.isPackaged ? path.join(process.resourcesPath, 'images/ck3.ico') : path.join(__dirname, '../images/ck3.ico'),
    autoHideMenuBar: true,
    webPreferences: { preload: path.join(__dirname, 'preload.cjs'), contextIsolation: true,
      nodeIntegration: false, sandbox: true, webSecurity: true }
  });
  window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  window.webContents.on('will-navigate', (event) => event.preventDefault());
  window.webContents.session.setPermissionRequestHandler((_contents, _permission, callback) => callback(false));
  window.webContents.session.setPermissionCheckHandler(() => false);
  await window.loadURL(pageUrl);
}).catch((error) => { console.error(error.message); app.exit(1); });
app.on('before-quit', () => job?.cancel());
app.on('window-all-closed', () => app.quit());
