// Puts python.org's small Windows Python in updater/python, for the title rules.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync } from 'node:fs';
import { mkdir, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const VERSION = '3.11.9';
const SHA256 = '009d6bf7e3b2ddca3d784fa09f90fe54336d5b60f0e0f305c37f400bf83cfd3b';
const folder = path.resolve(fileURLToPath(new URL('../updater/python', import.meta.url)));

if (!existsSync(path.join(folder, 'python.exe'))) {
  const response = await fetch(`https://www.python.org/ftp/python/${VERSION}/python-${VERSION}-embed-amd64.zip`);
  if (!response.ok) throw new Error(`Python download failed: ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  const found = createHash('sha256').update(bytes).digest('hex');
  if (found !== SHA256) throw new Error(`The Python download has the wrong checksum: ${found}`);
  await mkdir(folder, { recursive: true });
  const zip = path.join(folder, 'python.zip');
  await writeFile(zip, bytes);
  // Windows ships bsdtar, which reads zip files.
  const tar = path.join(process.env.SystemRoot || 'C:/Windows', 'System32/tar.exe');
  const done = spawnSync(tar, ['-xf', zip, '-C', folder], { stdio: 'inherit' });
  await rm(zip);
  if (done.status !== 0) throw new Error('Python could not be unpacked.');
}
console.log(`Python ${VERSION} is in updater/python`);
