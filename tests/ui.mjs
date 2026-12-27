import {openDetails} from './webview.mjs';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createConnection } from 'node:net';
import { mkdir, writeFile, rm, appendFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StdioClientTransport } from '@modelcontextprotocol/sdk/client/stdio.js';
const root = resolve('tests/tmp/ui');
await rm(root, { recursive: true, force: true });
await mkdir(join(root, 'codex/sessions'), { recursive: true });
const now = Date.now(), stamp = offset => new Date(now + offset).toISOString();
const rows = [{ type: 'session_meta', timestamp: stamp(-3600000), payload: { id: 'ui-fixture', timestamp: stamp(-3600000) } }];
const models = ['gpt-6.1-sol', 'gpt-6-astra', 'a-very-long-model-name-that-must-not-overflow-the-panel'];
let input = 0, output = 0;
for (let i = 0; i < 3; i++) {
  input += 2100000 * (3 - i); output += 50000 * (3 - i);
  rows.push({ type: 'turn_context', payload: { model: models[i] } }, { type: 'event_msg', timestamp: stamp(-1800000 + i * 100000), payload: { type: 'token_count', info: { total_token_usage: { input_tokens: input, output_tokens: output, cached_input_tokens: input * .8, reasoning_output_tokens: output * .5 } } } });
}
const file = join(root, 'codex/sessions/fixture.jsonl');
await writeFile(file, rows.map(JSON.stringify).join('\n') + '\n');
const env = { ...process.env, MODELTIDE_DATA_DIR: join(root, 'data'), MODELTIDE_CODEX_DIR: join(root, 'codex'), MODELTIDE_TEST_STANDALONE: '1' };
delete env.ELECTRON_RUN_AS_NODE;
// A direct collector call simulates a tray change without the renderer IPC notification.
const trayTheme = theme => request('settings', {theme});
function request(method, params) { return new Promise((resolve, reject) => {
  const pipe = '\\\\.\\pipe\\modeltide-' + createHash('sha256').update(env.MODELTIDE_DATA_DIR).digest('hex').slice(0, 16);
  const socket = createConnection(pipe); let data = '';
  socket.setEncoding('utf8'); socket.setTimeout(4000, () => { socket.destroy(); reject(Error('pipe timeout')); });
  socket.on('error', reject); socket.on('connect', () => socket.write(JSON.stringify({ method, params }) + '\n'));
  socket.on('data', chunk => { data += chunk; if (!data.includes('\n')) return; socket.end(); const reply = JSON.parse(data); reply.error ? reject(Error(reply.error)) : resolve(reply.result); });
}); }

// Playwright's page predicate treats the Promise itself as truthy. Poll the
// resolved value when the assertion crosses the WebView2 bridge.
async function waitForBridge(page, predicate) {
  const deadline = Date.now() + 15000;
  do {
    if (await page.evaluate(predicate)) return;
    await new Promise(resolve => setTimeout(resolve, 50));
  } while (Date.now() < deadline);
  throw Error('Bridge condition timed out: ' + predicate);
}
const runtime = resolve(process.env.MODELTIDE_TEST_RUNTIME || 'dist');
const host = spawn(join(runtime,'ModelTide.exe'), ['--owner-pid='+process.pid], {env,windowsHide:true,stdio:'inherit'});
const exit = once(host, 'exit');
let app;
const errors = [];
let client;
try {
  app = await openDetails(runtime, env, host.pid);
  const page = app.page; page.on('pageerror', e => errors.push(e.message));
  await page.getByRole('heading', { name: 'ModelTide.' }).waitFor();
  await page.waitForFunction(() => document.querySelectorAll('.models li').length === 3);
  assert.equal(await page.getByAltText('ModelTide 托腮龙娘 Logo').evaluate(img => img.complete && img.naturalWidth === 256 && img.naturalHeight === 256), true);
  await page.screenshot({ path: join(root, 'panel.png') });
  assert.equal(await page.locator('.total-line strong').textContent(), '12.9M');
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
  assert.equal(await page.evaluate(async () => (await window.modeltide.state()).settings.theme), 'violet', 'legacy settings keep the original theme');
  assert.equal(await page.evaluate(async () => (await window.modeltide.state()).settings.refreshIntervalMinutes), 30);
  assert.equal(await page.locator('footer').innerText().then(t => /仅本机保留记录|归属待确认/.test(t)), false);
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('combobox', { name: '自动刷新间隔', exact: true }).selectOption('60');
  await waitForBridge(page, async () => (await window.modeltide.state()).settings.refreshIntervalMinutes === 60);
  await page.getByRole('combobox', { name: '自动刷新间隔', exact: true }).selectOption('custom');
  // A late tray notification for the previous preset must not unmount the custom editor.
  await page.evaluate(() => window.modeltide.settings({ refreshIntervalMinutes: 60 }));
  await page.getByRole('spinbutton', { name: '自定义间隔（分钟）', exact: true }).fill('45');
  await page.getByRole('spinbutton', { name: '自定义间隔（分钟）', exact: true }).press('Enter');
  await waitForBridge(page, async () => (await window.modeltide.state()).settings.refreshIntervalMinutes === 45);
  await assert.rejects(() => page.evaluate(() => window.modeltide.settings({ refreshIntervalMinutes: 0 })), /1–1440/);
  for (const [id, label] of [['dark', '深色'], ['light', '浅色'], ['violet', '龙娘淡紫']]) {
    await page.getByRole('radio', { name: label, exact: true }).click();
    await page.waitForFunction(id => document.documentElement.dataset.theme === id, id);
    assert.deepEqual(await page.locator('.panel').evaluate(el => {
      const css = getComputedStyle(el);
      return [css.borderRadius, css.backgroundColor, css.backgroundImage.includes('gradient')];
    }), ['28px', 'rgba(0, 0, 0, 0)', true], 'rounded translucent sheet on every theme');
    assert.equal(await page.evaluate(async () => (await window.modeltide.state()).settings.theme), id);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    await page.screenshot({ path: join(root, `settings-${id}.png`) });
    await page.getByRole('button', { name: '设置', exact: true }).click();
    await page.waitForFunction(() => document.querySelectorAll('.models li').length === 3);
    await page.screenshot({ path: join(root, `theme-${id}.png`) });
    assert.ok(await page.locator('.panel-body').evaluate(el => el.scrollWidth <= el.clientWidth), 'overview fits the window');
    await page.getByRole('button', { name: '设置', exact: true }).click();
  }
  await trayTheme('dark');
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark', undefined, { timeout: 4000 });
  assert.equal(await page.getByRole('radio', { name: '深色', exact: true }).isChecked(), true);
  await trayTheme('violet');
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'violet', undefined, { timeout: 4000 });
  await assert.rejects(() => page.evaluate(() => window.modeltide.settings({ theme: 'bad-theme' })), /不支持的界面主题/);
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('combobox', { name: '模型筛选' }).selectOption('gpt-6.1-sol');
  await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '6.5M');
  await page.getByRole('button', { name: '近 7 天', exact: true }).click();
  await page.getByRole('heading', { name: '每日潮汐' }).waitFor();
  await page.getByRole('combobox', { name: '模型筛选' }).selectOption('');
  await page.getByRole('button', { name: '自定义', exact: true }).click();
  await page.getByLabel('开始日期').fill('2020-01-01'); await page.getByLabel('结束日期').fill('2020-01-02');
  await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '—');
  assert.match(await page.locator('.empty').textContent(), /暂无用量记录/);
  await page.getByRole('button', { name: '设置', exact: true }).click();
  assert.equal(await page.getByRole('checkbox', { name: '仅在 Codex 中显示', exact: true }).isChecked(), true);
  await page.getByRole('checkbox', { name: '仅在 Codex 中显示', exact: true }).click();
  await waitForBridge(page, async () => (await window.modeltide.state()).settings.onlyInCodex === false);
  await page.waitForFunction(() => document.querySelector('.settings input[type=checkbox]')?.checked === false);
  await page.getByRole('button', { name: /^统计时区 / }).click();
  await page.getByLabel('搜索地区或时区').fill('北京');
  await page.getByRole('button', { name: '北京时间 · 北京 / 上海 Asia/Shanghai' }).click();
  await page.getByRole('button', { name: /^统计时区 北京时间/ }).waitFor();
  assert.equal(await page.getByRole('button', { name: /^统计时区 / }).getAttribute('aria-expanded'), 'false');
  assert.equal(await page.getByRole('button', { name: '保存时区' }).count(), 0);
  assert.equal(await page.evaluate(async () => (await window.modeltide.state()).settings.timezone), 'Asia/Shanghai');
  assert.equal(await page.evaluate(async () => (await window.modeltide.query({ range: 'today' })).query.timezone), 'Asia/Shanghai');
  await page.screenshot({ path: join(root, 'settings-zh.png') });
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('button', { name: '今天', exact: true }).click();
  await page.waitForFunction(() => document.querySelectorAll('.models li').length === 3);
  assert.equal(app.context.pages().length, 1);
  // Language switching, searchable regions, validation and saved preferences.
  await page.getByRole('button', { name: '设置', exact: true }).click();
  await page.getByRole('combobox', { name: '界面语言' }).selectOption('en');
  await page.getByRole('heading', { name: 'Widget settings' }).waitFor();
  assert.equal(await page.getByRole('checkbox', { name: 'Show only in Codex', exact: true }).isChecked(), false);
  assert.equal(await page.evaluate(() => document.documentElement.lang), 'en');
  await page.getByRole('radio', { name: 'Light', exact: true }).click();
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'light');
  await page.getByRole('button', { name: /^Statistics time zone / }).click();
  await page.getByLabel('Search region or time zone').fill('Kathmandu');
  await page.getByRole('button', { name: 'Kathmandu Asia/Kathmandu' }).click();
  await page.getByRole('button', { name: 'Statistics time zone Kathmandu', exact: true }).waitFor();
  assert.equal(await page.evaluate(async () => (await window.modeltide.state()).settings.timezone), 'Asia/Kathmandu');
  await page.getByRole('button', { name: /^Statistics time zone / }).click();
  await page.getByLabel('Search region or time zone').fill('Not/AZone');
  assert.equal(await page.locator('.timezone-options button').count(), 0);
  assert.equal(await page.evaluate(async () => (await window.modeltide.state()).settings.timezone), 'Asia/Kathmandu');
  await page.getByLabel('Search region or time zone').fill('Europe/Rome');
  await page.getByRole('button', { name: 'Europe/Rome Custom IANA time zone' }).click();
  await page.getByRole('button', { name: 'Statistics time zone Europe/Rome', exact: true }).waitFor();
  assert.equal(await page.evaluate(async () => (await window.modeltide.state()).settings.timezone), 'Europe/Rome');
  await page.getByRole('button', { name: /^Statistics time zone / }).click();
  await page.getByLabel('Search region or time zone').fill('Beijing');
  await page.screenshot({ path: join(root, 'timezone-picker-en.png') });
  await page.getByRole('button', { name: 'Beijing time · Beijing / Shanghai Asia/Shanghai' }).click();
  await page.getByRole('button', { name: /^Statistics time zone Beijing/ }).waitFor();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('heading', { name: 'Usage by model' }).waitFor();
  assert.equal(/[\u4e00-\u9fff]/.test(await page.locator('body').innerText()), false);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
  await page.screenshot({ path: join(root, 'panel-en.png') });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.screenshot({ path: join(root, 'settings-en.png') });
  const persisted = JSON.parse(await (await import('node:fs/promises')).readFile(join(root, 'data/settings.json'), 'utf8'));
  assert.equal(persisted.refreshIntervalMinutes, 45);
  assert.equal(persisted.language, 'en'); assert.equal(persisted.timezone, 'Asia/Shanghai');
  assert.equal(persisted.onlyInCodex, false); assert.equal(persisted.theme, 'light');
  await page.reload();
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'light');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: /^Statistics time zone Beijing/ }).waitFor();
  assert.equal(await page.getByRole('checkbox', { name: 'Show only in Codex', exact: true }).isChecked(), false);
  await page.getByRole('checkbox', { name: 'Show only in Codex', exact: true }).click();
  await waitForBridge(page, async () => (await window.modeltide.state()).settings.onlyInCodex === true);
  await page.getByRole('combobox', { name: 'Language', exact: true }).selectOption('zh-CN');
  await page.getByRole('heading', { name: '挂件设置' }).waitFor();
  await page.getByRole('button', { name: '设置', exact: true }).click();
  // MCP handshake, all three public tools, and structured reconciliation.
  client = new Client({ name: 'modeltide-test', version: '1.0.0' });
  const transport = new StdioClientTransport({ command: join(runtime,'modeltide-mcp.exe'), args: [], env });
  await client.connect(transport);
  assert.equal((await client.listTools()).tools.length, 3);
  const summary = await client.callTool({ name: 'get_usage_summary', arguments: { range: 'today' } });
  assert.equal(summary.structuredContent.summary.total, 12900000);
  const breakdown = await client.callTool({ name: 'get_usage_breakdown', arguments: { range: '30d' } });
  assert.equal(breakdown.structuredContent.models.reduce((n, m) => n + m.total, 0), 12900000);
  const opened = await client.callTool({ name: 'open_usage_widget', arguments: {} }); assert.equal(opened.structuredContent.opened, true);
  await page.locator('.panel').waitFor();
  const expandedMetrics = await page.evaluate(() => ({width: innerWidth, height: innerHeight}));
  // Queries do not scan: appended records stay unchanged until a manual refresh publishes all ranges.
  const next = { type: 'event_msg', timestamp: stamp(0), payload: { type: 'token_count', info: { total_token_usage: { input_tokens: input + 100, output_tokens: output + 20, cached_input_tokens: input * .8, reasoning_output_tokens: output * .5 } } } };
  const addedAt = Date.now(); await appendFile(file, JSON.stringify(next) + '\n');
  assert.equal((await page.evaluate(() => window.modeltide.query({ range: 'today' }))).summary.total, 12900000);
  await page.getByRole('button', { name: '刷新', exact: true }).click();
  await waitForBridge(page, async () => (await window.modeltide.query({ range: 'today' })).summary?.total === 12900120);
  const refreshed = await page.evaluate(() => Promise.all(['today', '7d', '30d'].map(range => window.modeltide.query({ range }))));
  assert.equal(new Set(refreshed.map(v => v.updatedAt)).size, 1, 'publish the three presets together');
  for (const value of refreshed) assert.equal(value.summary.total, 12900120);
  await page.waitForFunction(() => document.querySelector('.total-line')?.getAttribute('title')?.includes('12,900,120'));
  assert.equal(errors.length, 0, errors.join('\n'));
  await writeFile(join(root, 'report.json'), JSON.stringify({ passed: true, rendererErrors: errors, updateLatencyMs: Date.now() - addedAt, expandedMetrics, oneWindow: true }, null, 2));
  await client.close(); client = null;
  const closed = app.waitForExit(); await page.keyboard.press('Escape').catch(e => { if (!String(e).includes('closed')) throw e; }); await closed;
  console.log('PASS: UI ranges, filtering, empty state, settings, detail process exits on collapse, single window, MCP tools and incremental refresh.');
} finally {
  await client?.close(); await app?.close();
  if (host.exitCode === null) {
    await request('shutdown', { ownerPid: process.pid }).catch(() => host.kill());
    await exit;
  }
}
