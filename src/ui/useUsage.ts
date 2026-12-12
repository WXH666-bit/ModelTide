import { useEffect, useRef, useState } from 'react';
import { dateParts } from '../time';
import type { HostState, Query, Usage } from '../types';

const presets = ['today', '7d', '30d'] as const;
type Snapshot = { version: string; value: Usage };

function keyOf(q: Query, timezone: string, day: string) {
  const { range = 'today', model } = q;
  return JSON.stringify({ range, timezone, model, ...(range === 'custom' ? { start: q.start, end: q.end } : { end: day }) });
}

// A refresh can replace a complete result, never erase it with an indexing placeholder.
export function useUsage(q: Query, host: HostState) {
  const timezone = host.settings.timezone;
  const day = dateParts(Date.now(), timezone).day;
  const key = keyOf(q, timezone, day);
  const version = host.statisticsVersion;
  const [cache, setCache] = useState(new Map<string, Snapshot>());
  const [failure, setFailure] = useState({ key: '', message: '' });
  const [retry, setRetry] = useState(0);
  const requests = useRef(new Map<string, Promise<Usage>>());

  useEffect(() => {
    let active = true;
    const pinned = presets.map(range => keyOf({ range }, timezone, day));
    const load = async (id: string) => {
      if (cache.get(id)?.version === version) return;
      // Share the pending preset read when the user switches tabs before it completes.
      const token = JSON.stringify([id, version]);
      let request = requests.current.get(token);
      if (!request) {
        request = window.modeltide.query(JSON.parse(id)).finally(() => requests.current.delete(token));
        requests.current.set(token, request);
      }
      try {
        const value = await request;
        if (!active || value.coverage.state === 'indexing') return;
        if (keyOf(value.query, value.query.timezone, value.query.end) !== id) return;
        setCache(previous => {
          const next = new Map(previous);
          next.delete(id);
          next.set(id, { value, version });
          const extra = [...next.keys()].filter(k => !pinned.includes(k));
          if (extra.length > 6) next.delete(extra[0]);
          return next;
        });
      } catch (e: any) {
        if (active && id === key) setFailure({ key, message: e.message });
      }
    };
    setFailure({ key: '', message: '' });
    void load(key);
    // The collector has already computed these three. Never prefetch arbitrary SQL queries.
    if (host.lastRefreshAt) for (const id of pinned) if (id !== key) void load(id);
    return () => { active = false; };
  }, [key, version, retry]);

  return { key, data: cache.get(key)?.value, error: failure.key === key ? failure.message : '', retry: () => setRetry(i => i + 1) };
}
