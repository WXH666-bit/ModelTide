import type { Bridge, HostState } from '../types';

type WebView = {
  postMessage(value: unknown): void;
  addEventListener(type: 'message', callback: (e: MessageEvent) => void): void;
};

declare global { interface Window { chrome: { webview: WebView } } }

function connect(webview: WebView): Bridge {
  let next = 0;
  let collapsed = false;
  const pending = new Map<number, {resolve(value: any): void; reject(error: Error): void}>();
  const listeners = new Set<(state: HostState) => void>();
  webview.addEventListener('message', ({data}) => {
    if (data.open) {
      collapsed = false;
      // Use the same entry points as a new details process, without reloading WebView2.
      const hash = data.open === 'usage' ? '' : '#' + data.open;
      history.replaceState(null, '', location.pathname + hash);
      void notify().catch(() => {}).finally(() => window.dispatchEvent(new Event('modeltide-open')));
      return;
    }
    const request = pending.get(data.id);
    if (!request) return;
    pending.delete(data.id);
    if (data.error) request.reject(new Error(data.error));
    else request.resolve(data.result);
  });
  function call<T>(method: string, params: unknown = {}): Promise<T> {
    const id = ++next;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      webview.postMessage({ id, method, params });
    });
  }
  let sequence = 0;
  async function notify() {
    const id = ++sequence;
    const state = await call<HostState>('state');
    if (id === sequence) for (const listener of listeners) listener(state);
  }
  setInterval(() => {
    if (!collapsed) void notify().catch(() => {});
  }, 2000);
  return {
    query: q => call('query', q),
    state: () => call('state'),
    subscribe: callback => { listeners.add(callback); return () => listeners.delete(callback); },
    settings: async params => {
      const result = await call<HostState['settings']>('settings', params);
      await notify();
      return result;
    },
    action: async action => {
      if (action === 'collapse' || action === 'toggle') collapsed = true;
      await call('action', action);
      if (action === 'refresh') await notify();
    }
  };
}

if (!window.modeltide) {
  window.modeltide = connect(window.chrome.webview);
}
