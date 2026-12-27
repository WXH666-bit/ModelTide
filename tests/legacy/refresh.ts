import { setImmediate as yieldTurn } from 'node:timers/promises';
import { dateParts, resolveQuery } from '../../src/time';
import type { Query, Settings, Usage } from '../../src/types';

export { defaultRefreshMinutes, validRefreshMinutes } from '../../src/refresh-settings';
interface Source { scan(): Promise<void>; query(q: Query, now: number, timezone: string): Usage }

/** One owner for scanning and publishing complete, bounded usage snapshots. */
export class UsageRefresh {
  private common = new Map<string, Usage>();
  private extra = new Map<string, Usage>();
  private active: Promise<void> | null = null;
  private epoch = 0;
  private publishedEpoch = -1;
  private day = '';
  private attemptedAt: number | null = null;
  private stopped = false;
  private instance = Date.now().toString(36);
  version = 0;
  lastSuccess: number | null = null;
  error: string | undefined;
  constructor(private source: Source, private settings: () => Pick<Settings, 'timezone' | 'refreshIntervalMinutes'>, private now = Date.now) {}
  get status() {
    return { statisticsVersion: `${this.instance}:${this.version}:${this.epoch}`, refreshing: !!this.active,
      lastRefreshAt: this.lastSuccess === null ? null : new Date(this.lastSuccess).toISOString(),
      nextRefreshAt: this.next === null ? null : new Date(this.next).toISOString() };
  }
  private get next() {
    const base = this.error ? this.attemptedAt : this.lastSuccess;
    return base === null ? null : base + this.settings().refreshIntervalMinutes * 60000;
  }
  tick() {
    if (this.stopped) return;
    const day = dateParts(this.now(), this.settings().timezone).day;
    if (this.day && this.day !== day) this.invalidate();
    this.day = day;
    if (!this.active && (this.next === null || this.now() >= this.next)) void this.refresh();
  }
  invalidate() { this.epoch++; this.day = dateParts(this.now(), this.settings().timezone).day; void this.refresh(); }
  refresh(): Promise<void> {
    if (this.active) return this.active;
    if (this.stopped) return Promise.resolve();
    this.active = this.run().finally(() => {
      this.active = null;
      // A settings write may complete between publication and this continuation.
      if (!this.stopped && !this.error && this.publishedEpoch !== this.epoch) void this.refresh();
    });
    return this.active;
  }
  private async run() {
    this.attemptedAt = this.now();
    try {
      await this.source.scan();
      // A timezone/day change during an in-flight refresh rebuilds that same round.
      while (!this.stopped) {
        const epoch = this.epoch, now = this.now(), timezone = this.settings().timezone;
        const common = new Map<string, Usage>();
        for (const range of ['today', '7d', '30d'] as const) {
          const q = resolveQuery({ range }, now, timezone);
          common.set(JSON.stringify(q), this.source.query(q, now, timezone));
          await yieldTurn();
        }
        if (epoch !== this.epoch || dateParts(now, timezone).day !== dateParts(this.now(), timezone).day) continue;
        const completedAt = this.now();
        for (const [key, value] of common) common.set(key, { ...value, updatedAt: new Date(completedAt).toISOString() });
        this.common = common; this.extra.clear(); this.publishedEpoch = epoch;
        this.day = dateParts(completedAt, timezone).day;
        this.lastSuccess = completedAt; this.version++; this.error = undefined;
        break;
      }
    } catch (e: any) { this.error = e.message; }
  }
  query(raw: Query = {}): Usage {
    const now = this.now(), timezone = this.settings().timezone;
    const q = resolveQuery(raw, now, timezone), key = JSON.stringify(q);
    // Do not relabel yesterday's or the previous timezone's statistics.
    if (this.publishedEpoch === this.epoch) {
      const cached = this.common.get(key) ?? this.extra.get(key);
      if (cached) return cached;
    }
    if (this.active || this.lastSuccess === null || this.publishedEpoch !== this.epoch) {
      return { query: q, summary: null, models: [], availableModels: [], buckets: [], updatedAt: null,
        coverage: { first: null, last: null, state: 'indexing', issues: 0, files: 0, processedFiles: 0, message: '' } };
    }
    if (this.error) throw new Error(this.error);
    const usage = { ...this.source.query(q, now, timezone), updatedAt: new Date(this.lastSuccess).toISOString() };
    if (this.extra.size >= 6) this.extra.delete(this.extra.keys().next().value!);
    this.extra.set(key, usage); return usage;
  }
  async stop() { this.stopped = true; await this.active; }
}
