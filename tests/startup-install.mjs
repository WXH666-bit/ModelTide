import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { createConnection } from 'node:net';
import { resolve, join } from 'node:path';
const root = resolve('tests/tmp/startup-install'), data = join(root, 'data');
// Reuse the existing integration runtime, never a second copy of Electron or Node.
const appRoot = resolve(process.env.MODELTIDE_PACKAGED_ROOT || 'tests/tmp/update-install/app with spaces');
const { version } = JSON.parse(await readFile('package.json', 'utf8'));
const env = { ...process.env, MODELTIDE_DATA_DIR: data, MODELTIDE_TEST_STANDALONE: '1', MODELTIDE_TEST_STARTUP_REGISTRY: '1' };
const identity = 'modeltide-' + createHash('sha256').update(data).digest('hex').slice(0, 16);
const startupKey = 'HKCU\\Software\\ModelTide\\Tests\\' + identity;
const reg = (...args) => execFileSync('reg.exe', args, { encoding: 'utf8', windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
await mkdir(data, { recursive: true });
const preferences = { launchAtLogin: true, followCodex: false, theme: 'light', language: 'en', timezone: 'Asia/Shanghai' };
await writeFile(join(data, 'settings.json'), JSON.stringify(preferences));
try {
  try { reg('delete', startupKey, '/f'); } catch {}
  const setup = spawn(resolve(`release/ModelTide-${version}-Setup-x64.exe`), ['/S /UPDATE /D=' + appRoot], { env, windowsHide: true, windowsVerbatimArguments: true, stdio: 'ignore' });
  await new Promise((resolve, reject) => { setup.once('error', reject); setup.once('exit', code => code === 0 ? resolve() : reject(Error(`Installer exited ${code}`))); });
  assert.ok(reg('query', startupKey, '/v', 'ModelTideWatcher').includes('"' + join(appRoot, 'ModelTide-Watcher.exe') + '"'));
  assert.throws(() => reg('query', startupKey, '/v', 'ModelTide'));
  assert.deepEqual(JSON.parse(await readFile(join(data, 'settings.json'), 'utf8')), preferences);
  await assert.rejects(() => new Promise((resolve, reject) => {
    const socket = createConnection('\\\\.\\pipe\\' + identity);
    socket.on('connect', () => { socket.destroy(); resolve(); }); socket.on('error', reject);
  }), 'installer startup repair does not start the collector');
  await writeFile(join(root, 'report.json'), JSON.stringify({ version, passed: true, reinstallRestoresWatcherStartup: true, settingsPreserved: true, collectorNotStarted: true }, null, 2));
  console.log('PASS: reinstall restores watcher-only sign-in entry from saved settings without running the widget.');
} finally { try { reg('delete', startupKey, '/f'); } catch {} }
