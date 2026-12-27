use crate::platform::wide;
use anyhow::{ensure, Result};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

pub const PANEL_HIDDEN: u32 = WM_APP + 20;
pub const OPEN_PANEL: u32 = WM_APP + 21;
pub const SHOW_USAGE: usize = 0;
pub const SHOW_SETTINGS: usize = 1;
pub const SHOW_INTERVAL: usize = 2;

pub fn icon() -> HICON {
    unsafe { LoadIconW(GetModuleHandleW(null()), 1usize as _) }
}
pub unsafe fn create(class: &str, title: &str, exstyle: u32, proc: WNDPROC) -> Result<HWND> {
    let name = wide(class);
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: proc,
        hInstance: instance,
        lpszClassName: name.as_ptr(),
        hIcon: icon(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    };
    ensure!(
        RegisterClassW(&wc) != 0,
        "{}",
        std::io::Error::last_os_error()
    );
    let hwnd = CreateWindowExW(
        exstyle,
        name.as_ptr(),
        wide(title).as_ptr(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    ensure!(!hwnd.is_null(), "{}", std::io::Error::last_os_error());
    Ok(hwnd)
}
pub unsafe fn area(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(monitor, &mut info);
    info.rcWork
}
pub unsafe fn scale(hwnd: HWND) -> f32 {
    GetDpiForWindow(hwnd).max(96) as f32 / 96.
}
pub fn px(x: f32, scale: f32) -> i32 {
    (x * scale).round() as i32
}

#[repr(C)]
struct Policy {
    state: i32,
    flags: i32,
    tint: u32,
    animation: i32,
}
#[repr(C)]
struct Composition {
    attribute: i32,
    data: *const Policy,
    size: usize,
}
#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn SetWindowCompositionAttribute(hwnd: HWND, settings: *const Composition) -> i32;
}

pub unsafe fn glass(hwnd: HWND, shape: Option<(i32, i32, i32, i32, i32)>) {
    if let Some((x, y, r, b, d)) = shape {
        let region = CreateRoundRectRgn(x, y, r + 1, b + 1, d, d);
        if SetWindowRgn(hwnd, region, 1) == 0 {
            DeleteObject(region);
        }
    }
    let policy = Policy {
        state: if shape.is_some() { 4 } else { 0 },
        flags: 0x10,
        tint: 0x10282020,
        animation: 0,
    };
    SetWindowCompositionAttribute(
        hwnd,
        &Composition {
            attribute: 19,
            data: &policy,
            size: std::mem::size_of::<Policy>(),
        },
    );
    if shape.is_none() {
        SetWindowRgn(hwnd, null_mut(), 1);
    }
}
