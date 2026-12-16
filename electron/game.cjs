'use strict';
// Finds the installed CK3, whose own files decide what 1.21 allows where.
const { execFile } = require('node:child_process');
const fs = require('node:fs/promises');
const path = require('node:path');

const STEAM_FOLDER = 'steamapps/common/Crusader Kings III';

async function inspectFolder(folder) {
  if (!folder || !path.isAbsolute(folder)) return null;
  for (const root of [folder, path.dirname(folder)]) {
    const game = path.join(root, 'game');
    try {
      if (!(await fs.stat(path.join(game, 'common'))).isDirectory()) continue;
      const settings = JSON.parse((await fs.readFile(path.join(root, 'launcher/launcher-settings.json'), 'utf8')).replace(/^\uFEFF/, ''));
      const version = String(settings.rawVersion || '');
      return { folder: root, game, version, supported: /^1\.21(\.|$)/.test(version) };
    } catch { /* Not a CK3 folder. */ }
  }
  return null;
}
function steamPath() {
  if (process.platform !== 'win32') return Promise.resolve(null);
  const reg = path.join(process.env.SystemRoot || 'C:\\Windows', 'System32', 'reg.exe');
  return new Promise(resolve => {
    execFile(reg, ['query', 'HKCU\\Software\\Valve\\Steam', '/v', 'SteamPath'], { windowsHide: true, timeout: 10_000 },
      (error, output) => resolve(error ? null : /SteamPath\s+REG_SZ\s+(.+)/.exec(output)?.[1].trim() || null));
  });
}
const libraries = (vdf) => [...vdf.matchAll(/"path"\s+"((?:[^"\\]|\\.)*)"/g)].map(m => m[1].replace(/\\(.)/g, '$1'));
async function steamFolders() {
  const steam = await steamPath() || 'C:\\Program Files (x86)\\Steam';
  const vdf = await fs.readFile(path.join(steam, 'steamapps/libraryfolders.vdf'), 'utf8').catch(() => '');
  return [...new Set([steam, ...libraries(vdf)].map(f => path.resolve(f)))].map(f => path.join(f, STEAM_FOLDER));
}
/** The first 1.21 install, or else any install, so its version can be shown. */
async function findGame(saved, folders = steamFolders) {
  const found = [];
  for (const folder of [saved, ...await folders()]) {
    const game = await inspectFolder(folder);
    if (game?.supported) return game;
    if (game) found.push(game);
  }
  return found[0] || null;
}
async function savedFolder(file) {
  try { return JSON.parse(await fs.readFile(file, 'utf8')).folder; } catch { return null; }
}
const saveFolder = (file, folder) => fs.writeFile(file, JSON.stringify({ folder }) + '\n');
module.exports = { inspectFolder, libraries, findGame, savedFolder, saveFolder };
