import './bridge';
import React, { useEffect, useLayoutEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import type { HostState } from '../types';
import { t } from '../locale';
import { applyTheme, defaultTheme } from '../theme';
import Panel from './panel';
import './style.css';
import './theme.css';
const bridge = window.modeltide;
function App() {
  const [host, setHost] = useState<HostState>();
  const [error, setError] = useState('');
  const [opening, setOpening] = useState(0);
  const language = host?.settings.language ?? 'zh-CN';
  const theme = host?.settings.theme ?? defaultTheme;
  useLayoutEffect(() => applyTheme(theme, document.documentElement), [theme]);
  useLayoutEffect(() => {
    if (opening) window.chrome.webview.postMessage({ method: 'present' });
  }, [opening]);
  useEffect(() => {
    let active = true;
    void bridge.state().then(value => { if (active) setHost(value); }).catch(e => active && setError(e.message));
    const unsubscribe = bridge.subscribe(setHost);
    const reopen = () => setOpening(i => i + 1);
    window.addEventListener('modeltide-open', reopen);
    return () => { active = false; unsubscribe(); window.removeEventListener('modeltide-open', reopen); };
  }, []);
  useEffect(() => { document.documentElement.lang = language; document.title = t(language, 'title'); }, [language]);
  useEffect(() => { const key = (e: KeyboardEvent) => { if (e.key === 'Escape') void bridge.action('collapse'); }; window.addEventListener('keydown', key); return () => window.removeEventListener('keydown', key); }, []);
  const loading = <div className="loading-panel">ModelTide <span>{error || t(language, 'opening')}</span></div>;
  return host ? <Panel key={opening} host={host}/> : loading;
}
createRoot(document.getElementById('root')!).render(<App/>);
