'use strict';
// A mod with a smaller map leaves land out of a save. CK3 puts it back when it loads the converted save and gives it to
// existing rulers, most of it to one of them. Here it gets rulers of its own first, as 1.16 saves do.
const { createHash } = require('node:crypto');
const fs = require('node:fs/promises');
const { LAND } = require('./conversion.cjs');

/** Runs `convert` on the save, or on a copy with its missing land back if any is missing. */
async function withLand(native, data, convert) {
  const filled = data.outputPath + '.land.ck3';
  try {
    let land;
    try {
      land = await native.writeCandidate(data.filePath, filled, data.expected, LAND, data.landReferencePath);
    } catch (error) {
      const result = await convert(data);
      return { ...result, problems: [`Land missing from this save's map could not be checked (${error.message})`, ...result.problems] };
    }
    if (!land.changes.length) {
      const result = await convert(data);
      return { ...result, problems: [...land.problems, ...result.problems] };
    }
    const result = await convert({ ...data, filePath: filled, expected: land.outputGamestateSha256 });
    const sourceSha256 = createHash('sha256').update(await fs.readFile(data.filePath)).digest('hex');
    if (sourceSha256 !== land.sourceSha256) throw new Error('The save changed since it was checked. Try again.');
    const provinces = land.changes.filter(change => change.rule === 'restored-province' && /^provinces\/\d+$/.test(change.path)).length;
    return { ...result, sourceSha256, sourceGamestateSha256: land.sourceGamestateSha256, compatibilityBefore: land.compatibilityBefore,
      rules: [{ id: 'land', name: 'Land restored', edited: provinces, left: 0,
        notes: ['This save\'s map was missing land. It was added back, with new rulers of its own.'] }, ...(result.rules || [])],
      problems: [...land.problems, ...result.problems] };
  } finally { await fs.rm(filled, { force: true }); }
}
module.exports = { withLand };
