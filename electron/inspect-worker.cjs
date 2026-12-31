'use strict';
const { PREPARE, UPGRADE } = require('./conversion.cjs');
const { prepare } = require('./titles.cjs');
const { withLand } = require('./land.cjs');
process.parentPort.once('message', async ({ data }) => {
  try {
    const native = require(data.nativePath);
    const value = data.operation === 'convert' && data.mode === UPGRADE
      ? await withLand(native, data, d => native.writeCandidate(d.filePath, d.outputPath, d.expected, d.mode, d.referencePath))
      : data.operation === 'convert'
      ? await native.writeCandidate(data.filePath, data.outputPath, data.expected, data.mode, data.referencePath || undefined)
      : data.mode === PREPARE
        ? await withLand(native, data, d => prepare(native, d))
      : data.operation === 'update'
        ? await native.updateSave(data.filePath, data.outputPath, data.expected, data.mode, data.referencePath, data.gameDir, data.witnessPath, data.userDir, data.keepMods)
      : data.operation === 'lint'
        ? await native.lintSave(data.filePath, data.expected)
        : await native.inspectSave(data.filePath);
    process.parentPort.postMessage({ ok: true, value });
  } catch (error) {
    process.parentPort.postMessage({ ok: false, error: error instanceof Error ? error.message : String(error) });
  }
});
