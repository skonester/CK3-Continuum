'use strict';
// Lists saves from their plain-text header alone, so a folder of 50 MB saves reads instantly.
const fs = require('node:fs/promises');
const path = require('node:path');
const { PREPARE, REPAIR } = require('./conversion.cjs');

const MAX_METADATA = 4 * 1024 * 1024;
const REPORT_HEAD = 64 * 1024;
const START_DATES = ['867.1.1', '1066.9.15', '1178.10.1'];
// The 1.20.0.3 game we ship ran for two days. Steam no longer offers that version, so it can't be saved again.
const SHIPPED_120 = { version: '1.20.0.3', date: '1066.9.17' };

/** Scalars by path, such as "meta_coat_of_arms/color1". The first value of a repeated key wins. */
function readFields(text) {
  const fields = new Map(), stack = [];
  let key = null, last = null;
  for (const [token] of text.matchAll(/"(?:[^"\\]|\\.)*"|[{}=]|[^\s{}="]+/g)) {
    if (token === '=') { key = last; last = null; }
    else if (token === '{') { stack.push(key ?? ''); key = last = null; }
    else if (token === '}') { stack.pop(); key = last = null; }
    else {
      const value = token.startsWith('"') ? token.slice(1, -1).replace(/\\(.)/g, '$1') : token;
      if (key !== null) {
        const name = [...stack.slice(1), key].join('/');
        if (!fields.has(name)) fields.set(name, value);
        key = last = null;
      } else last = value;
    }
  }
  return fields;
}
async function readHead(file, bytes) {
  const handle = await fs.open(file, 'r');
  try {
    const buffer = Buffer.alloc(bytes);
    return buffer.subarray(0, (await handle.read(buffer, 0, bytes, 0)).bytesRead);
  } finally { await handle.close(); }
}
/** Which of our conversions wrote this save: from the report beside it, or its name if the report was left behind. */
async function profileOf(file) {
  const head = await readHead(file + '.conversion.json', REPORT_HEAD).catch(() => null);
  const reported = head && /"profile": "([^"]+)"/.exec(head.toString('utf8'))?.[1];
  if (reported) return reported;
  const name = path.basename(file);
  if (/_prepared_for_1\.21/.test(name)) return PREPARE;
  return /_(?:repaired|converted_to)_1\.21/.test(name) ? REPAIR : null;
}
async function readSave(file) {
  const info = await fs.stat(file);
  if (!info.isFile()) throw new Error('Choose a .ck3 save file.');
  const entry = {
    path: file, name: path.basename(file, path.extname(file)), modified: info.mtimeMs, bytes: info.size,
    readable: false, version: '', date: '', player: '', title: '', ironman: false, mods: 0, arms: null, profile: null
  };
  // SAV, format (2), kind (2), checksum (8), metadata length (8). Kinds 00 and 02 hold text.
  const header = /^SAV\d\d(\d\d)[0-9a-f]{8}([0-9a-f]{8})\r?\n/i.exec((await readHead(file, 32)).toString('latin1'));
  const length = header ? parseInt(header[2], 16) : 0;
  if (!header || !['00', '02'].includes(header[1]) || !length || length > MAX_METADATA) return entry;
  const metadata = (await readHead(file, header[0].length + length)).subarray(header[0].length).toString('utf8');
  const fields = readFields(metadata);
  const get = key => (fields.get(key) || '').replace(/[\u0000-\u001f]/g, '');
  const arms = key => get('meta_coat_of_arms/' + key);
  return {
    ...entry, readable: Boolean(get('version')), version: get('version'), date: get('meta_date'),
    player: get('meta_player_name'), title: get('meta_title_name'), ironman: get('ironman') === 'yes',
    mods: /\n\tmods=\{([^{}]*)\}/.exec(metadata)?.[1].match(/"[^"]*"/g)?.length || 0,
    arms: arms('color1') ? { pattern: arms('pattern'), color1: arms('color1'), color2: arms('color2'), emblem: arms('colored_emblem/color1') } : null,
    profile: await profileOf(file)
  };
}
/** Newest first. Saves that vanish or are still being written are skipped until the next look. */
async function listSaves(folder) {
  const names = await fs.readdir(folder).catch(() => []);
  const saves = await Promise.all(names.filter(n => /\.ck3$/i.test(n)).map(n => readSave(path.join(folder, n)).catch(() => null)));
  return saves.filter(Boolean).sort((a, b) => b.modified - a.modified);
}
/** A new game of the wanted version: the healthy example the conversions compare against. */
const isReference = (save, wanted) => save.readable && !save.profile &&
  (START_DATES.includes(save.date) || (save.version === SHIPPED_120.version && save.date === SHIPPED_120.date)) &&
  (save.version === wanted || (wanted === '1.21' && save.version.startsWith('1.21.')));
const OUR_SUFFIX = /(?:_(?:updated_to_[\d.]+|prepared_for_1\.21|converted_to_1\.21|repaired_1\.21|unchanged_copy|writer_control_v[\d.]+|\d[\d.]+_test_v[\d.]+))+(?: \(\d+\))?$/;
/** A name that replaces neither a save nor its report. */
async function freeName(folder, stem, suffix) {
  const base = stem.replace(OUR_SUFFIX, '') + suffix;
  for (let n = 1; ; n++) {
    const file = path.join(folder, base + (n > 1 ? ` (${n})` : '') + '.ck3');
    const taken = await Promise.all([file, file + '.conversion.json'].map(f => fs.lstat(f).then(() => true, e => e.code !== 'ENOENT')));
    if (!taken.includes(true)) return file;
  }
}
module.exports = { readFields, readSave, listSaves, isReference, freeName };
