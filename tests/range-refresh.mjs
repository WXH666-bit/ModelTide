import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { chromium } from 'playwright';

const root = resolve('tests/tmp/range-refresh');
await mkdir(root, { recursive: true });
const browser = await chromium.launch({ channel: 'msedge', headless: true, args: ['--allow-file-access-from-files'] });
try {
  const page = await browser.newPage({ viewport: { width: 420, height: 560 } });
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  await page.addInitScript(() => {
    const host = { statisticsVersion: '1', refreshing: false, lastRefreshAt: null, nextRefreshAt: null, expanded: true, attached: true, settings: { refreshIntervalMinutes: 30, timezone: 'UTC', language: 'zh-CN', theme: 'dark', offset: null, launchAtLogin: false, followCodex: false, alwaysOnTop: true, onlyInCodex: true } };
    const listeners = new Set();
    const state = window.rangeTest = { pending: {}, maxPending: {}, calls: [], failures: false, delay: { today: 20, '7d': 450, '30d': 650 } };
    // Scale the production 2s notification / >2s query timings down for a deterministic race.
    setInterval(() => { for (const fn of listeners) fn(structuredClone(host)); }, 200);
    window.modeltide = {
      state: async () => structuredClone(host),
      settings: async values => { Object.assign(host.settings, values); for (const fn of listeners) fn(structuredClone(host)); return structuredClone(host.settings); },
      subscribe: fn => { listeners.add(fn); return () => listeners.delete(fn); },
      action: async () => { host.statisticsVersion = String(Number(host.statisticsVersion) + 1); for (const fn of listeners) fn(structuredClone(host)); },
      query: q => {
        const key = JSON.stringify(q);
        state.pending[key] = (state.pending[key] || 0) + 1;
        state.maxPending[key] = Math.max(state.maxPending[key] || 0, state.pending[key]);
        state.calls.push(structuredClone(q));
        const fail = state.failures;
        const indexing = state.indexing;
        return new Promise((resolve, reject) => setTimeout(() => {
          state.pending[key]--;
          if (indexing) { resolve({ query: q, coverage: { state: 'indexing' }, summary: null }); return; }
          if (fail) { reject(Error('Synthetic query failed')); return; }
          const days = q.range === '7d' ? 7 : q.range === '30d' ? 30 : 1;
          const total = (days === 7 ? 360 : days === 30 ? 840 : 120) + (q.timezone === 'Asia/Shanghai' ? 10 : 0);
          const summary = { input: total, output: 0, cached: 0, reasoning: 0, total, sessions: days === 1 ? 1 : days === 7 ? 2 : 3 };
          resolve({ query: { ...q, timezone: q.timezone || host.settings.timezone, start: q.start ?? q.end, end: q.end }, summary,
            models: [{ model: 'synthetic', ...summary, share: 1 }], availableModels: ['synthetic'],
            buckets: Array.from({ length: days === 1 ? 24 : days }, (_, i) => ({ key: String(i), label: String(i), total: i === 0 ? total : null })),
            coverage: { first: '2026-11-01T00:00:00Z', last: '2026-11-30T00:00:00Z', state: 'available', issues: 0, files: 3, processedFiles: 3, message: '' }, updatedAt: new Date().toISOString() });
        }, state.delay[q.range] ?? 20));
      }
    };
  });
  const runtime = resolve(process.env.MODELTIDE_TEST_RUNTIME || 'dist');
  await page.goto(pathToFileURL(join(runtime, 'ui/index.html')).href);
  await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '120');
  await page.getByRole('button', { name: '近 7 天', exact: true }).click();
  if (process.env.MODELTIDE_EXPECT_RANGE_BUG === '1') {
    await page.waitForTimeout(1800);
    assert.equal(await page.locator('.total-line strong').textContent(), '120');
    assert.equal(await page.locator('.trend h2').textContent(), '今日潮汐');
    console.log('REPRODUCED: selected 7 days but today totals/hourly chart remain while overlapping refreshes discard completed queries.');
  } else {
    assert.equal(await page.locator('.total-line strong').textContent(), '', 'cold range must not display today totals or an empty result');
    assert.equal(await page.locator('.trend').count(), 0, 'old chart must not be relabeled with the new range');
    await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '360', undefined, { timeout: 3000 });
    assert.equal(await page.locator('.trend h2').textContent(), '每日潮汐');
    const count = await page.evaluate(() => window.rangeTest.calls.length);
    await page.waitForTimeout(700);
    assert.equal(await page.evaluate(() => window.rangeTest.calls.length), count, 'unchanged status must not request usage');
    await page.evaluate(() => window.modeltide.settings({ theme: 'light', language: 'zh-CN' }));
    assert.equal(await page.evaluate(() => window.rangeTest.calls.length), count, 'appearance changes must not request usage');
    await page.getByRole('button', { name: '刷新', exact: true }).click();
    await page.waitForTimeout(600);
    assert.equal(await page.evaluate(() => window.rangeTest.calls.length), count + 1, 'new statistics version refreshes once');
    await page.getByRole('button', { name: '近 30 天', exact: true }).click();
    assert.equal(await page.locator('.total-line .skeleton').count(), 1);
    await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '840', undefined, { timeout: 3000 });
    assert.equal(await page.locator('.trend .chart-hit').count(), 30);
    await page.screenshot({ path: join(root, 'month.png') });
    const max = await page.evaluate(() => Math.max(...Object.values(window.rangeTest.maxPending)));
    assert.equal(max, 1, 'notifications must not overlap queries for the same selection');
    // A slow response from a previous selection must not overwrite a faster newer selection.
    await page.getByRole('button', { name: '近 7 天', exact: true }).click();
    assert.equal(await page.locator('.total-line strong').textContent(), '360', 'warm week visible synchronously');
    assert.equal(await page.locator('.trend .chart-hit').count(), 7);
    await page.getByRole('button', { name: '今天', exact: true }).click();
    assert.equal(await page.locator('.total-line strong').textContent(), '120', 'warm today visible synchronously');
    await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '120');
    await page.waitForTimeout(800);
    assert.equal(await page.locator('.total-line strong').textContent(), '120');
    await page.getByRole('button', { name: '近 30 天', exact: true }).click();
    await page.evaluate(() => window.modeltide.settings({ timezone: 'Asia/Shanghai' }));
    await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '850', undefined, { timeout: 3000 });
    await page.waitForTimeout(800);
    assert.equal(await page.locator('.total-line strong').textContent(), '850');
    await page.evaluate(() => { window.rangeTest.failures = true; });
    await page.getByRole('button', { name: '近 7 天', exact: true }).click();
    await page.getByRole('alert').waitFor();
    assert.equal(await page.locator('.total-line strong').textContent(), '—');
    await page.evaluate(() => { window.rangeTest.failures = false; });
    await page.getByRole('button', { name: '重试', exact: true }).click();
    await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '370', undefined, { timeout: 3000 });
    // Failed and indexing responses must not replace a good result or its chart.
    for (const mode of ['failures', 'indexing']) {
      await page.evaluate(mode => { window.rangeTest[mode] = true; return window.modeltide.action('refresh'); }, mode);
      await page.waitForFunction(() => !Object.values(window.rangeTest.pending).some(Boolean));
      if (mode === 'failures') await page.getByRole('alert').waitFor();
      assert.equal(await page.locator('.total-line strong').textContent(), '370');
      assert.equal(await page.locator('.trend .chart-hit').count(), 7);
      await page.evaluate(mode => { window.rangeTest[mode] = false; }, mode);
    }
    await page.getByRole('button', { name: '设置', exact: true }).click();
    assert.equal(await page.locator('footer').count(), 0);
    const switchesVisible = await page.locator('.settings .checkbox').evaluateAll(rows => rows.length === 4 &&
      rows.every(row => row.getBoundingClientRect().bottom <= document.querySelector('.panel-body').getBoundingClientRect().bottom));
    assert.ok(switchesVisible, 'all four settings switches fit at the default interval');
    await page.screenshot({ path: join(root, 'settings.png'), omitBackground: true });
    // Reuse one document. Record the page already mounted when the native window may be shown.
    await page.evaluate(() => {
      window.rangeTest.presented = [];
      window.chrome.webview = { postMessage({ method }) {
        if (method === 'present') window.rangeTest.presented.push(
          document.querySelector('.settings input[type="number"]') ? 'interval' :
          document.querySelector('.settings') ? 'settings' : 'usage'
        );
      } };
    });
    const entries = ['interval', 'settings', 'usage', 'usage'];
    for (const [i, entry] of entries.entries()) {
      await page.evaluate(entry => {
        history.replaceState(null, '', entry === 'usage' ? location.pathname : '#' + entry);
        window.dispatchEvent(new Event('modeltide-open'));
      }, entry);
      await page.waitForFunction(n => window.rangeTest.presented.length >= n, i + 1);
    }
    assert.deepEqual(await page.evaluate(() => window.rangeTest.presented), entries);
    await page.waitForFunction(() => document.querySelector('.total-line strong')?.textContent === '130');
    assert.equal(await page.locator('.trend .chart-hit').count(), 24, 'reopening usage resets the previous range');
    assert.deepEqual(errors, []);
    await writeFile(join(root, 'report.json'), JSON.stringify({ passed: true, slowQueriesSurviveRefresh: true, staleResultsHidden: true, rapidSwitches: true, timezoneSwitch: true, retry: true, maxConcurrentPerSelection: max }, null, 2));
    console.log('PASS: slow 7/30-day queries, refresh coalescing, loading state, stale responses, timezone change, retry and panel reopening.');
  }
} finally { await browser.close(); }
