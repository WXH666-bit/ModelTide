import test from 'node:test';
import assert from 'node:assert/strict';
import { setImmediate as yieldTurn } from 'node:timers/promises';
import { UsageRefresh, defaultRefreshMinutes, validRefreshMinutes } from './legacy/refresh';
import { resolveQuery } from '../src/time';
import type { Usage } from '../src/types';

function fixture(time = '2026-11-09T08:00:00Z') {
  let now = Date.parse(time), scans = 0, queries = 0, failure = false;
  let release: (() => void) | undefined;
  const settings = { timezone: 'UTC', refreshIntervalMinutes: defaultRefreshMinutes };
  const source = {
    async scan() { scans++; if (release) await new Promise<void>(resolve => { release = resolve; }); if (failure) throw Error('synthetic scan failure'); },
    query(raw: any, at: number, tz: string): Usage {
      queries++;
      const query = resolveQuery(raw, at, tz);
      return { query, summary: { input: scans, output: 0, cached: 0, reasoning: 0, total: scans, sessions: 1 }, models: [], availableModels: [], buckets: [],
        coverage: { first: null, last: null, state: 'available', issues: 0, files: 1, processedFiles: 1, message: '' }, updatedAt: new Date(at).toISOString() };
    }
  };
  const refresh = new UsageRefresh(source, () => settings, () => now);
  return { refresh, settings, counts: () => ({ scans, queries }), advance: (ms: number) => { now += ms; },
    fail: (value: boolean) => { failure = value; }, hold: () => { release = () => {}; }, release: () => { const fn = release; release = undefined; fn?.(); } };
}

test('interval validation and default', () => {
  assert.equal(defaultRefreshMinutes, 30);
  for (const value of [1, 5, 30, 1440]) assert.ok(validRefreshMinutes(value));
  for (const value of [0, -1, 1441, 1.5, NaN, Infinity, '30', null]) assert.equal(validRefreshMinutes(value), false);
});

test('startup warms three ranges once; light polls and range switching never scan or aggregate', async () => {
  const f = fixture();
  assert.equal(f.refresh.query().summary, null);
  await f.refresh.refresh();
  assert.deepEqual(f.counts(), { scans: 1, queries: 3 });
  for (let i = 0; i < 50; i++) for (const range of ['today', '7d', '30d'] as const) { f.refresh.tick(); assert.equal(f.refresh.query({ range }).summary?.total, 1); }
  assert.deepEqual(f.counts(), { scans: 1, queries: 3 });
  f.advance(29 * 60000); f.refresh.tick(); assert.equal(f.counts().scans, 1);
  f.advance(60000); f.refresh.tick(); await f.refresh.refresh();
  assert.deepEqual(f.counts(), { scans: 2, queries: 6 });
  for (const range of ['today', '7d', '30d'] as const) assert.equal(f.refresh.query({ range }).updatedAt, f.refresh.status.lastRefreshAt);
});

test('interval changes use last success; sleep resumes once, failed attempts do not spin', async () => {
  const f = fixture(); await f.refresh.refresh(); f.advance(10 * 60000);
  f.settings.refreshIntervalMinutes = 5; f.refresh.tick(); await f.refresh.refresh();
  assert.equal(f.counts().scans, 2);
  f.settings.refreshIntervalMinutes = 120; f.advance(30 * 60000); f.refresh.tick(); assert.equal(f.counts().scans, 2);
  f.advance(8 * 3600000); f.refresh.tick(); await f.refresh.refresh(); f.refresh.tick(); assert.equal(f.counts().scans, 3);
  const before = f.refresh.status.lastRefreshAt;
  f.fail(true); await f.refresh.refresh(); assert.match(f.refresh.error!, /failure/);
  for (let i = 0; i < 20; i++) f.refresh.tick();
  assert.equal(f.counts().scans, 4); assert.equal(f.refresh.status.lastRefreshAt, before);
  assert.equal(f.refresh.query().summary?.total, 3);
  f.fail(false); await f.refresh.refresh(); assert.equal(f.refresh.error, undefined);
  assert.equal(f.refresh.query().summary?.total, 5);
  await f.refresh.stop(); f.advance(86400000); f.refresh.tick(); await f.refresh.refresh(); assert.equal(f.counts().scans, 5);
});

test('manual and automatic requests coalesce; previous values retained until atomic publication', async () => {
  const f = fixture(); await f.refresh.refresh(); f.hold();
  const first = f.refresh.refresh(); assert.equal(f.refresh.refresh(), first);
  for (let i = 0; i < 10; i++) { f.refresh.tick(); assert.equal(f.refresh.query({ range: '30d' }).summary?.total, 1); }
  assert.equal(f.refresh.query({ range: 'month' }).coverage.state, 'indexing');
  assert.equal(f.refresh.version, 1); f.release(); await first;
  assert.deepEqual(f.counts(), { scans: 2, queries: 6 }); assert.equal(f.refresh.version, 2);
  assert.equal(f.refresh.query().summary?.total, 2);
});

test('timezone and local midnight discard old labels, including DST boundaries', async () => {
  const f = fixture('2026-11-01T06:59:59Z'); f.settings.timezone = 'America/Los_Angeles';
  await f.refresh.refresh(); assert.equal(f.refresh.query().query.start, '2026-10-31');
  f.advance(1000); f.hold(); f.refresh.tick();
  assert.equal(f.refresh.query().summary, null); assert.equal(f.refresh.query().query.start, '2026-11-01');
  f.settings.timezone = 'Asia/Shanghai'; f.refresh.invalidate(); f.release(); await f.refresh.refresh();
  assert.equal(f.refresh.query().query.timezone, 'Asia/Shanghai'); assert.equal(f.counts().scans, 2);
  const first = f.refresh.query(); assert.equal(first.query.start, '2026-11-01');
  const g = fixture('2026-11-02T07:59:59Z'); g.settings.timezone = 'America/Los_Angeles'; await g.refresh.refresh();
  assert.equal(g.refresh.query().query.start, '2026-11-01'); g.advance(1000); g.refresh.tick(); await g.refresh.refresh();
  assert.equal(g.refresh.query().query.start, '2026-11-02');
});

test('extra queries are bounded while common ranges stay pinned; settings changes during prewarm publish latest zone', async () => {
  const f = fixture(); await f.refresh.refresh();
  f.refresh.query({ range: 'month' }); f.refresh.query({ range: 'month' }); assert.equal(f.counts().queries, 4);
  for (let i = 0; i < 10; i++) f.refresh.query({ model: `model-${i}` });
  assert.equal(f.refresh.query({ range: '7d' }).summary?.total, 1); assert.equal(f.counts().queries, 14);
  f.refresh.query({ range: 'month' }); assert.equal(f.counts().queries, 15);
  const run = f.refresh.refresh(); await yieldTurn(); f.settings.timezone = 'Asia/Tokyo'; f.refresh.invalidate(); await run;
  assert.equal(f.refresh.query().query.timezone, 'Asia/Tokyo'); assert.equal(f.counts().scans, 2);
});
