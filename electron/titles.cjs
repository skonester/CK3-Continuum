'use strict';
// Titles, duchies and county capitals are moved to the 1.21 map by ck3-save-updater, in updater/.
const { spawn } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs/promises');
const path = require('node:path');

/** Writes `output` from the 1.20 save `input`; gives back the checksum of what it read and what each rule did. */
function moveTitles(folder, { input, output, reference, gameDir }) {
  return new Promise((resolve, reject) => {
    // -I keeps the user's own Python settings out; -B writes nothing beside the app.
    const child = spawn(path.join(folder, 'python/python.exe'),
      ['-I', '-B', '-X', 'utf8', path.join(folder, 'titles.py'), input, output, reference, gameDir],
      { windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'] });
    let answer = '', errors = '';
    child.stdout.setEncoding('utf8').on('data', text => { answer += text; });
    child.stderr.setEncoding('utf8').on('data', text => { errors = (errors + text).slice(-20_000); });
    child.stdin.on('error', () => {});
    child.on('error', error => reject(new Error('The title step could not start: ' + error.message)));
    child.on('close', code => {
      if (code === 0) {
        try { return resolve(JSON.parse(answer)); } catch { /* Reported below. */ }
      }
      reject(new Error('The title step failed: ' + (errors.trim().split(/\r?\n/).pop() || 'exit code ' + code)));
    });
  });
}
/** 1.20 to 1.21: the title rules first, then every other rule on their result. */
async function prepare(native, data) {
  const titled = data.outputPath + '.titles.ck3';
  try {
    const titles = await moveTitles(data.updaterPath,
      { input: data.filePath, output: titled, reference: data.referencePath, gameDir: data.gameDir });
    if (titles.source !== data.expected) throw new Error('The save changed since it was checked. Try again.');
    const { gamestateSha256 } = await native.inspectSave(titled);
    const result = await native.updateSave(titled, data.outputPath, gamestateSha256, data.mode, data.referencePath, data.gameDir,
      undefined, data.userDir, data.keepMods);
    const sourceSha256 = createHash('sha256').update(await fs.readFile(data.filePath)).digest('hex');
    return { ...result, sourceSha256, sourceGamestateSha256: titles.source, rules: [...titles.rules, ...result.rules] };
  } finally { await fs.rm(titled, { force: true }); }
}
module.exports = { prepare };
