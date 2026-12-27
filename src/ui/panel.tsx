import React, { useEffect, useRef, useState } from 'react';
import type { HostState, Query, Range, Usage } from '../types';
import { t, timezones, type Language, type MessageKey } from '../locale';
import { DragHandle } from './components';
import { compact, exact } from './format';
import { validTimezone } from '../time';
import { validRefreshMinutes } from '../refresh-settings';
import { themes, themeIds, defaultTheme } from '../theme';
import { useUsage } from './useUsage';
const bridge = window.modeltide;
const rangeKeys: [Range, MessageKey][] = [['today', 'today'], ['7d', 'week'], ['30d', 'month30'], ['month', 'month'], ['custom', 'custom']];

function RefreshSetting({ minutes, language, onChange }: { minutes: number; language: Language; onChange: (v: { refreshIntervalMinutes: number }) => Promise<void> }) {
  const presets = [5, 15, 30, 60, 120];
  const editInterval = location.hash === '#interval';
  const [custom, setCustom] = useState(editInterval || !presets.includes(minutes));
  const [draft, setDraft] = useState(String(minutes));
  const [invalid, setInvalid] = useState(false);
  const editing = useRef(editInterval);
  useEffect(() => { if (!editing.current) { setDraft(String(minutes)); setCustom(!presets.includes(minutes)); } }, [minutes]);
  const save = async () => { const value = Number(draft); setInvalid(!validRefreshMinutes(value)); if (validRefreshMinutes(value)) { if (value !== minutes) await onChange({ refreshIntervalMinutes: value }); editing.current = false; setDraft(String(value)); } };
  return <div>
    <label>{t(language, 'refreshInterval')}<select aria-label={t(language, 'refreshInterval')} value={custom ? 'custom' : String(minutes)} onChange={e => { const isCustom = e.target.value === 'custom'; editing.current = isCustom; setCustom(isCustom); setInvalid(false); if (!isCustom) void onChange({ refreshIntervalMinutes: Number(e.target.value) }); }}>
      {presets.map(value => <option key={value} value={value}>{t(language, 'refreshMinutes', { minutes: value })}</option>)}<option value="custom">{t(language, 'custom')}</option>
    </select></label>
    {custom && <label>{t(language, 'customRefresh')}<input aria-label={t(language, 'customRefresh')} autoFocus={editInterval} type="number" min="1" max="1440" step="1" value={draft} onChange={e => { editing.current = true; setDraft(e.target.value); }} onBlur={() => void save()} onKeyDown={e => { if (e.key === 'Enter') void save(); }}/></label>}
    {invalid && <p role="alert">{t(language, 'invalidRefreshInterval')}</p>}
  </div>;
}

function Trend({ data, language }: { data: Usage; language: Language }) {
  const [hovered, setHovered] = useState<number | null>(null);
  const b = data.buckets, max = Math.max(1, ...b.map(r => r.total ?? 0));
  const pow = 10 ** Math.floor(Math.log10(max)), top = Math.ceil(max / pow) * pow;
  const left = 39, width = 320, h = 64, step = width / Math.max(1, b.length);
  const ticks = new Set([0, Math.floor(b.length / 3), Math.floor(b.length * 2 / 3), b.length - 1]);
  const detail = hovered !== null ? b[hovered] : null;
  return <section className="trend" aria-label={t(language, 'trend')}>
    <div className="section-head"><h2>{t(language, data.query.range === 'today' ? 'hourlyTrend' : 'dailyTrend')}</h2><span>{detail ? detail.label + ' · ' + (detail.total == null ? t(language, 'noRecord') : exact(detail.total)) : 'Token / ' + t(language, data.query.range === 'today' ? 'hour' : 'day')}</span></div>
    <svg viewBox="0 0 368 96" role="img" aria-label={t(language, 'chartDescription')}>
      <defs><linearGradient id="bar-tint" x2="0" y2="1">
        <stop stopColor="var(--bar-top)"/><stop offset="1" stopColor="var(--bar-base)"/>
      </linearGradient></defs>
      {[0, .5, 1].map(f => <g key={f}><line x1={left} x2={360} y1={h - f * h + 7} y2={h - f * h + 7} className="gridline"/><text x={left - 6} y={h - f * h + 11} textAnchor="end" className="axis">{compact(top * f)}</text></g>)}
      {b.map((row, i) => <g key={row.key} onMouseEnter={() => setHovered(i)} onMouseLeave={() => setHovered(null)}>
        <rect className="chart-hit" x={left + i * step} y={0} width={step} height={76}><title>{row.label + ': ' + (row.total == null ? t(language, 'noUsage') : exact(row.total) + ' Tokens')}</title></rect>
        {row.total != null && <rect className="bar" rx={Math.min(3, step / 5)} x={left + i * step + Math.min(1.5, step / 6)} y={h + 7 - row.total / top * h} width={Math.max(.4, step - Math.min(3, step / 3))} height={Math.max(1, row.total / top * h)}/>}
        {ticks.has(i) && <text x={left + i * step + step / 2} y={91} textAnchor={i === 0 ? 'start' : i === b.length - 1 ? 'end' : 'middle'} className="axis">{data.query.range === 'today' ? row.label.split(' ')[0] : row.label}</text>}
      </g>)}
    </svg>
  </section>;
}

export default function Panel({ host }: { host: HostState }) {
  const language = host.settings.language ?? 'zh-CN';
  const text = (key: MessageKey, values?: Record<string, string | number>) => t(language, key, values);
  const [q, setQ] = useState<Query>({ range: 'today' });
  const { data, key: queryKey, error: queryError, retry } = useUsage(q, host);
  const [actionError, setError] = useState('');
  const error = queryError || actionError;
  const [settingsOpen, setSettingsOpen] = useState(location.hash === '#settings' || location.hash === '#interval');
  const [themeBusy, setThemeBusy] = useState(false);
  const [zonesOpen, setZonesOpen] = useState(false);
  const [zoneBusy, setZoneBusy] = useState(false);
  const [zoneError, setZoneError] = useState('');
  const [zoneSearch, setZoneSearch] = useState('');
  const chooseRange = (range: Range) => setQ(old => ({ range, model: old.model, ...(range === 'custom' ? { start: data?.query.start, end: data?.query.end } : {}) }));
  const change = async (value: Parameters<typeof bridge.settings>[0]) => { try { await bridge.settings(value); setError(''); } catch (e: any) { setError(e.message); } };
  const summary = data?.summary;
  const availableModels = data?.availableModels ?? [];
  const ranges = rangeKeys.map(([key, label]) => [key, text(label)] as const);
  const filteredZones = timezones.filter(zone => (zone.id + ' ' + zone['zh-CN'] + ' ' + zone.en).toLowerCase().includes(zoneSearch.trim().toLowerCase()));
  const customZone = zoneSearch.trim();
  const showCustomZone = customZone && !timezones.some(zone => zone.id.toLowerCase() === customZone.toLowerCase()) && validTimezone(customZone);
  const selectZone = async (timezone: string) => {
    setZoneBusy(true); setZoneError('');
    try { await bridge.settings({ timezone }); setZonesOpen(false); setZoneSearch(''); }
    catch (e: any) { setZoneError(e.message); }
    finally { setZoneBusy(false); }
  };
  const refresh = async () => {
    setError('');
    try { await bridge.action('refresh'); } catch (e: any) { setError(e.message); }
  };
  const loading = !data && !error && !host.error;
  const metric = (n?: number) => loading ? <i className="skeleton" aria-hidden="true"/> : compact(n);
  const formatDate = (date: string | null | undefined) => date ? new Intl.DateTimeFormat(language, { timeZone: host.settings.timezone }).format(new Date(date)) : '—';
  return <main className="panel">
    <header>
      <DragHandle className="brand" title={text('drag')}>
        <img src="./assets/logo.png" alt={text('logo')} draggable="false"/>
        <h1>ModelTide<span className="brand-dot">.</span></h1>
      </DragHandle>
      <button className="icon-button" aria-label={text(host.refreshing ? 'refreshing' : 'refresh')} title={text('refresh')} disabled={host.refreshing} onClick={() => void refresh()}>
        <svg className={host.refreshing ? 'spinner' : ''} viewBox="0 0 24 24" aria-hidden="true"><path d="M3 12a9 9 0 0 1 16-5l2 2m0-6v6h-6M21 12a9 9 0 0 1-16 5l-2-2m0 6v-6h6"/></svg>
      </button>
      <button className="icon-button" aria-label={text('settings')} title={text('settings')} aria-pressed={settingsOpen} onClick={() => setSettingsOpen(!settingsOpen)}><svg viewBox="0 0 24 24" aria-hidden="true" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round"><path d="m9.5 3-.6 2.3-2 .9-2.1-.6-2.5 4.3 1.6 1.7v2.3L2.3 15.6l2.5 4.3 2.1-.6 2 .9.6 2.3h5l.6-2.3 2-.9 2.1.6 2.5-4.3-1.6-1.7v-2.3l1.6-1.7-2.5-4.3-2.1.6-2-.9L14.5 3Z" transform="translate(0 -1) scale(1 .96)"/><circle cx="12" cy="12" r="3.4"/></svg></button>
      <button className="icon-button" aria-label={text('close')} title={text('closeHint')} onClick={() => void bridge.action('collapse')}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m5 9 7 7 7-7"/></svg>
      </button>
    </header>
    <div className="panel-body" key={settingsOpen ? 'settings' : 'usage'}>
      {settingsOpen ? <section className="settings">
        <h2>{text('widgetSettings')}</h2>
        <fieldset className="theme-picker">
          <legend>{text('theme')}</legend>
          <div className="theme-choices">{themeIds.map(id => <label className="theme-choice" key={id}>
            <input type="radio" name="theme" value={id} checked={(host.settings.theme ?? defaultTheme) === id} disabled={themeBusy} onChange={() => { setThemeBusy(true); void change({ theme: id }).finally(() => setThemeBusy(false)); }}/>
            <span className="theme-preview" data-preview={id} aria-hidden="true"><i/><i/><i/></span>
            <span>{text(themes[id].label as MessageKey)}</span>
          </label>)}</div>
        </fieldset>
        <RefreshSetting minutes={host.settings.refreshIntervalMinutes ?? 30} language={language} onChange={change}/>
        <label>{text('language')}<select aria-label={text('language')} value={language} onChange={e => void change({ language: e.target.value as Language })}><option value="zh-CN">简体中文</option><option value="en">English</option></select></label>
        <div className="timezone-setting">
          <span id="timezone-label">{text('timezone')}</span>
          <button className="timezone-trigger" type="button" aria-labelledby="timezone-label timezone-value" aria-expanded={zonesOpen} aria-controls="timezone-choices" disabled={zoneBusy} onClick={() => { setZonesOpen(!zonesOpen); setZoneSearch(''); }}><span id="timezone-value">{zoneBusy ? text('savingTimezone') : timezones.find(zone => zone.id === host.settings.timezone)?.[language] ?? host.settings.timezone}</span><span aria-hidden="true">{zonesOpen ? '▴' : '▾'}</span></button>
          {zonesOpen && <div className="timezone-picker" id="timezone-choices" aria-busy={zoneBusy}>
            <input type="search" aria-label={text('searchTimezone')} value={zoneSearch} onChange={e => setZoneSearch(e.target.value)} placeholder={text('timezonePlaceholder')} spellCheck={false} autoFocus disabled={zoneBusy}/>
            <div className="timezone-options" role="group" aria-label={text('chooseTimezone')}>
              {filteredZones.map(zone => <button key={zone.id} type="button" disabled={zoneBusy} aria-pressed={host.settings.timezone === zone.id} onClick={() => void selectZone(zone.id)}><span>{zone[language]}</span><small>{zone.id}</small></button>)}
              {showCustomZone && <button type="button" disabled={zoneBusy} aria-pressed={host.settings.timezone === customZone} onClick={() => void selectZone(customZone)}><span>{customZone}</span><small>{text('customTimezone')}</small></button>}
              {!filteredZones.length && !showCustomZone && <p>{text('noTimezone')}</p>}
            </div>
          </div>}
          {zoneError && <p className="error" role="alert">{zoneError}</p>}
        </div>
        {(['onlyInCodex', 'followCodex', 'launchAtLogin', 'alwaysOnTop'] as const).map(key => <label className="checkbox" key={key} title={key === 'onlyInCodex' ? text('onlyInCodexHint') : key === 'followCodex' ? text('followCodexHint') : key === 'launchAtLogin' ? text('launchAtLoginHint') : undefined}><input type="checkbox" checked={host.settings[key]} onChange={e => void change({ [key]: e.target.checked })}/>{text(key)}</label>)}
        <p>{text('startupHint')}</p>
      </section> : <>
        <nav className="range-tabs" aria-label={text('ranges')}>{ranges.map(([value, label]) => <button key={value} aria-pressed={q.range === value} className={q.range === value ? 'active' : ''} onClick={() => chooseRange(value)}>{label}</button>)}</nav>
        {q.range === 'custom' && <div className="custom-range"><input aria-label={text('startDate')} type="date" value={q.start ?? ''} onChange={e => setQ({ ...q, start: e.target.value })}/><span>—</span><input aria-label={text('endDate')} type="date" value={q.end ?? ''} onChange={e => setQ({ ...q, end: e.target.value })}/></div>}
        <div className="scope-line"><span className="eyebrow">{text('usage', { range: ranges.find(r => r[0] === q.range)?.[1] ?? '' })}</span><select aria-label={text('modelFilter')} value={q.model ?? ''} onChange={e => setQ({ ...q, model: e.target.value || undefined })}><option value="">{text('allModels')}</option>{q.model && !availableModels.includes(q.model) && <option value={q.model}>{q.model}</option>}{availableModels.map(m => <option key={m} value={m}>{m}</option>)}</select></div>
        <section className="total-block" aria-busy={loading || host.refreshing}><div><div className="total-line" title={summary ? exact(summary.total) + ' Tokens' : undefined}><strong className="value-roll" key={summary?.total}>{metric(summary?.total)}</strong><span>Tokens</span></div></div><div className="session-count"><strong>{loading ? metric() : summary?.sessions ?? '—'}</strong><span>{text('sessions')}</span></div></section>
        <section className="metrics" aria-label={text('metrics')}>{(['input', 'output', 'cached', 'reasoning'] as const).map(key => <div key={key} title={text((key + 'Hint') as MessageKey) + ' · ' + exact(summary?.[key])}><span>{text(key)}</span><strong>{metric(summary?.[key])}</strong></div>)}</section>
        {data ? <Trend key={queryKey} data={data} language={language}/> : loading && <div className="pending" role="status">{text('loading')}</div>}
        <section className="models"><div className="section-head"><h2>{text('models')}</h2>{data && <span>{text('modelCount', { count: data.models.length })}</span>}</div>{data?.models.length ? <ol>{data.models.map((row, i) => <li key={row.model}><span className="rank">{String(i + 1).padStart(2, '0')}</span><div className="model-info"><span className="model-name" title={row.model}>{row.model === 'unknown' ? text('unknownModel') : row.model}</span><div className="model-track"><i style={{ width: row.share * 100 + '%' }}/></div></div><div className="model-value" title={exact(row.total)}><strong>{compact(row.total)}</strong><span>{(row.share * 100).toFixed(1)}%</span></div></li>)}</ol> : data && <p className="empty">{text('empty')}</p>}</section>
      </>}
      {(error || host.error) && <div className="error" role="alert">{error || host.error}<button onClick={() => { if (host.error || actionError) void refresh(); else retry(); }}>{text('retry')}</button></div>}
    </div>
    {!settingsOpen && <footer>
      <div className="freshness"><span className={data?.coverage.state === 'partial' ? 'notice-light' : 'fresh-light'}/><span>{data?.updatedAt ? text('updated', { time: new Intl.DateTimeFormat(language, { timeZone: host.settings.timezone, hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' }).format(new Date(data.updatedAt)) }) : text('waiting')}</span>
        <button className="current-timezone" title={text('currentTimezone') + ' · ' + host.settings.timezone} onClick={() => setSettingsOpen(true)}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/></svg>
          <span>{timezones.find(zone => zone.id === host.settings.timezone)?.[language] ?? host.settings.timezone}</span>
        </button>
      </div>
      <p>{text('coverage')} {formatDate(data?.coverage.first)} — {formatDate(data?.coverage.last)}</p>
    </footer>}
  </main>;
}
