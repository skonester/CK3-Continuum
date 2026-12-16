'use strict';
const { PREPARE } = require('./conversion.cjs');
const { prepare } = require('./titles.cjs');
process.parentPort.once('message', async ({ data }) => {
  try {
    const native = require(data.nativePath);
    const value = data.operation === 'convert'
      ? await native.writeCandidate(data.filePath, data.outputPath, data.expected, data.mode, data.referencePath || undefined)
      : data.mode === PREPARE
        ? await prepare(native, data)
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
