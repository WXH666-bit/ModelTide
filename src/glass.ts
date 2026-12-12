import type { BrowserWindow } from 'electron';
import koffi from 'koffi';

// Match the native widget's acrylic policy. Clip the backdrop as well as the
// renderer: a transparent CSS corner alone still leaves a rectangular gray blur.
export function applyGlass(win: BrowserWindow) {
  const user = koffi.load('user32.dll'), gdi = koffi.load('gdi32.dll');
  const dpiForWindow = user.func('uint32 __stdcall GetDpiForWindow(uintptr_t hwnd)');
  const bounds = user.func('int __stdcall GetWindowRect(uintptr_t hwnd, _Out_ int32 *rect)');
  const roundRect = gdi.func('uintptr_t __stdcall CreateRoundRectRgn(int, int, int, int, int, int)');
  const clip = user.func('int __stdcall SetWindowRgn(uintptr_t hwnd, uintptr_t region, int redraw)');
  const release = gdi.func('int __stdcall DeleteObject(uintptr_t object)');
  const Accent = koffi.struct({ state: 'int', flags: 'int', tint: 'uint32', animation: 'int' });
  const Composition = koffi.struct({ attribute: 'int', data: koffi.pointer(Accent), size: 'size_t' });
  const compose = user.func('SetWindowCompositionAttribute', 'int', ['uintptr_t', koffi.pointer(Composition)]);
  const hwnd = win.getNativeWindowHandle().readBigUInt64LE();
  let lastShape = '';
  function update() {
    const rect = new Int32Array(4);
    if (!bounds(hwnd, rect)) return;
    const w = rect[2] - rect[0], h = rect[3] - rect[1];
    const diameter = Math.round(2 * 28 * dpiForWindow(hwnd) / 96); // --panel-radius in theme.css
    const shape = [w, h, diameter].join('/');
    if (lastShape === shape || !w || !h) return;
    lastShape = shape;
    const region = roundRect(0, 0, w + 1, h + 1, diameter, diameter);
    if (!region) return;
    if (!clip(hwnd, region, 1)) { release(region); return; }
    // Windows owns the region following a successful SetWindowRgn.
    compose(hwnd, { attribute: 19, data: { state: 4, flags: 0x10, tint: 0x10282020, animation: 0 }, size: koffi.sizeof(Accent) });
  }
  update();
  win.on('resize', update);
  win.on('moved', update);
}
