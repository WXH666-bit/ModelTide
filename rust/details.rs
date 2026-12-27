#![windows_subsystem = "windows"]
use anyhow::Result;
use modeltide::{arg, data_dir, ipc, platform::*, sibling, window::*};
use serde_json::{json, Value};
use std::{
    env,
    ptr::null_mut,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use webview2_com::{
    take_pwstr, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, WebMessageReceivedEventHandler,
};
use windows::{
    core::{w, Interface, PCWSTR, PWSTR},
    Win32::{
        Foundation::{E_POINTER, HWND as WinHwnd, RECT as WinRect},
        System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED},
    },
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::ReleaseCapture, WindowsAndMessaging::*},
};

const REPLY: u32 = WM_APP + 1;
const COLLAPSE: u32 = WM_APP + 2;
const PRESENT: u32 = WM_APP + 3;
const KEEP_ALIVE: Duration = Duration::from_secs(30);
const URL: &str = "https://modeltide.local/index.html";

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_CLOSE => PostQuitMessage(0),
        WM_DPICHANGED => {
            let b = &*(l as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                b.left,
                b.top,
                b.right - b.left,
                b.bottom - b.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}
unsafe fn controller(hwnd: HWND) -> Result<ICoreWebView2Controller> {
    // Elevated Windows runners ignore WEBVIEW2_* environment overrides.
    let profile = wide(data_dir().join("WebView2"));
    let options = CoreWebView2EnvironmentOptions::default();
    if isolated() {
        if let Some(port) = arg("--test-cdp-port=") {
            let port = port.parse::<std::num::NonZeroU16>()?;
            options.set_additional_browser_arguments(format!("--remote-debugging-port={port}"));
        }
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(profile.as_ptr()),
                &options,
                &handler,
            )
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |code, env| {
            code?;
            let _ = tx.send(env);
            Ok(())
        }),
    )?;
    let environment = rx
        .recv()?
        .ok_or_else(|| windows::core::Error::from(E_POINTER))?;
    let (tx, rx) = mpsc::channel();
    let parent = WinHwnd(hwnd);
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            environment
                .CreateCoreWebView2Controller(parent, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |code, controller| {
            code?;
            let _ = tx.send(controller);
            Ok(())
        }),
    )?;
    Ok(rx
        .recv()?
        .ok_or_else(|| windows::core::Error::from(E_POINTER))?)
}
unsafe fn resize(
    hwnd: HWND,
    ctrl: &ICoreWebView2Controller,
    previous: &mut (i32, i32),
) -> Result<()> {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    if *previous != (r.right, r.bottom) {
        *previous = (r.right, r.bottom);
        ctrl.SetBounds(WinRect {
            left: 0,
            top: 0,
            right: r.right,
            bottom: r.bottom,
        })?;
        glass(hwnd, Some((0, 0, r.right, r.bottom, px(56., scale(hwnd)))));
    }
    Ok(())
}
unsafe fn position(hwnd: HWND, x: i32, y: i32) {
    let work = area(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST));
    SetWindowPos(hwnd, null_mut(), x, y, 1, 1, SWP_NOZORDER | SWP_NOACTIVATE);
    let dpi = scale(hwnd);
    let (width, height) = (px(420., dpi), px(560., dpi));
    SetWindowPos(
        hwnd,
        null_mut(),
        (x - width / 2).min(work.right - width).max(work.left),
        (y + px(8., dpi)).min(work.bottom - height).max(work.top),
        width,
        height,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
}
unsafe fn run() -> Result<()> {
    let Some(_lock) = single("-details")? else {
        return Ok(());
    };
    let owner = arg("--widget-owner=")
        .and_then(|v| v.parse().ok())
        .map(process)
        .transpose()?;
    let widget = arg("--widget-hwnd=")
        .and_then(|v| v.parse::<usize>().ok())
        .map(|v| v as HWND);
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let hwnd = create(
        "ModelTideDetails",
        "ModelTide",
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        Some(proc),
    )?;
    let x = arg("--center-x=")
        .and_then(|v| v.parse().ok())
        .unwrap_or(360);
    let y = arg("--top-y=").and_then(|v| v.parse().ok()).unwrap_or(132);
    position(hwnd, x, y);
    let ctrl = controller(hwnd)?;
    ctrl.cast::<ICoreWebView2Controller2>()?
        .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
            A: 0,
            R: 0,
            G: 0,
            B: 0,
        })?;
    let mut bounds = (0, 0);
    resize(hwnd, &ctrl, &mut bounds)?;
    ctrl.SetIsVisible(true)?;
    let web = ctrl.CoreWebView2()?;
    let settings = web.Settings()?;
    settings.SetAreDefaultContextMenusEnabled(false)?;
    settings.SetAreDevToolsEnabled(isolated())?;
    settings.SetIsZoomControlEnabled(false)?;
    web.cast::<ICoreWebView2_3>()?
        .SetVirtualHostNameToFolderMapping(
            w!("modeltide.local"),
            PCWSTR(wide(sibling("ui")).as_ptr()),
            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY,
        )?;
    let mut token = 0;
    web.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(|_, e| {
            if let Some(e) = e {
                let mut uri = PWSTR::null();
                e.Uri(&mut uri)?;
                let s = take_pwstr(uri);
                e.SetCancel(
                    s != URL && s != format!("{URL}#settings") && s != format!("{URL}#interval"),
                )?
            }
            Ok(())
        })),
        &mut token,
    )?;
    web.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(|_, e| {
            if let Some(e) = e {
                e.SetHandled(true)?
            }
            Ok(())
        })),
        &mut token,
    )?;
    let (send, mut jobs) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let (responses, receive) = mpsc::channel();
    let target = hwnd as usize;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    thread::spawn(move || {
        runtime.block_on(async move {
            while let Some(req) = jobs.recv().await {
                let output = responses.clone();
                tokio::spawn(async move {
                    let result = match req["method"].as_str() {
                        Some(method @ ("settings" | "state" | "query")) => {
                            ipc::request(method, req["params"].clone()).await
                        }
                        Some("action") => match req["params"].as_str() {
                            Some(a @ ("refresh" | "reset" | "quit")) => {
                                ipc::request(a, Value::Null).await
                            }
                            _ => Ok(Value::Null),
                        },
                        _ => Err(anyhow::anyhow!("Unknown method")),
                    };
                    let mut reply = json!({"id":req["id"]});
                    match result {
                        Ok(v) => reply["result"] = v,
                        Err(e) => reply["error"] = json!(e.to_string()),
                    }
                    if output.send(reply).is_ok() {
                        PostMessageW(target as HWND, REPLY, 0, 0);
                    }
                });
            }
        })
    });
    web.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut source = PWSTR::null();
                a.Source(&mut source)?;
                if take_pwstr(source).split('#').next() != Some(URL) {
                    return Ok(());
                }
                let mut p = PWSTR::null();
                a.WebMessageAsJson(&mut p)?;
                if let Ok(req) = serde_json::from_str::<Value>(&take_pwstr(p)) {
                    if req["method"] == "present" {
                        PostMessageW(target as HWND, PRESENT, 0, 0);
                        return Ok(());
                    }
                    if req["method"] == "action" {
                        match req["params"].as_str() {
                            Some("collapse" | "toggle") => {
                                PostMessageW(target as HWND, COLLAPSE, 0, 0);
                            }
                            Some("drag-start") => {
                                ReleaseCapture();
                                PostMessageW(
                                    target as HWND,
                                    WM_NCLBUTTONDOWN,
                                    HTCAPTION as usize,
                                    GetMessagePos() as isize,
                                );
                            }
                            _ => {}
                        }
                    }
                    let _ = send.send(req);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    let page = if env::args().any(|a| a == "--interval") {
        format!("{URL}#interval")
    } else if env::args().any(|a| a == "--settings") {
        format!("{URL}#settings")
    } else {
        URL.to_owned()
    };
    web.Navigate(PCWSTR(wide(page).as_ptr()))?;
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetTimer(hwnd, 1, 300, None);
    let mut msg = MSG::default();
    let mut top = true;
    let mut hidden_since: Option<Instant> = None;
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.hwnd == hwnd && msg.message == COLLAPSE {
            let Some(widget) = widget else { break };
            if hidden_since.is_none() {
                ShowWindow(hwnd, SW_HIDE);
                ctrl.SetIsVisible(false)?;
                hidden_since = Some(Instant::now());
                if PostMessageW(widget, PANEL_HIDDEN, std::process::id() as usize, 0) == 0 {
                    break;
                }
            }
        } else if msg.hwnd == hwnd && msg.message == OPEN_PANEL && hidden_since.is_some() {
            let Some(widget) = widget else { break };
            let mut rect = RECT::default();
            if GetWindowRect(widget, &mut rect) == 0 {
                break;
            }
            position(hwnd, (rect.left + rect.right) / 2, rect.top);
            resize(hwnd, &ctrl, &mut bounds)?;
            ctrl.SetIsVisible(true)?;
            let page = match msg.wParam {
                SHOW_SETTINGS => "settings",
                SHOW_INTERVAL => "interval",
                _ => "usage",
            };
            web.PostWebMessageAsJson(PCWSTR(wide(json!({"open":page}).to_string()).as_ptr()))?;
            hidden_since = None;
        } else if msg.hwnd == hwnd && msg.message == PRESENT && hidden_since.is_none() {
            // Show only after React has switched to the requested page.
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        } else if msg.hwnd == hwnd && msg.message == REPLY {
            for reply in receive.try_iter() {
                if let Some(next) = reply["result"]["settings"]["alwaysOnTop"].as_bool() {
                    if top != next {
                        top = next;
                        SetWindowPos(
                            hwnd,
                            if top { HWND_TOPMOST } else { HWND_NOTOPMOST },
                            0,
                            0,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
                        );
                    }
                }
                web.PostWebMessageAsJson(PCWSTR(wide(reply.to_string()).as_ptr()))?;
            }
        } else if msg.hwnd == hwnd && msg.message == WM_TIMER {
            if owner.as_ref().is_some_and(|h| exited(h, 0))
                || hidden_since.is_some_and(|since| since.elapsed() >= KEEP_ALIVE)
            {
                break;
            }
            if hidden_since.is_none() {
                resize(hwnd, &ctrl, &mut bounds)?;
            }
        } else {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    ctrl.Close()?;
    DestroyWindow(hwnd);
    Ok(())
}
fn main() {
    if let Err(e) = unsafe { run() } {
        if isolated() {
            eprintln!("{e:#}")
        } else {
            alert(&format!("ModelTide · WebView2\n{e:#}"))
        }
        std::process::exit(1);
    }
}
