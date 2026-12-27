use crate::face::{self, Action, Face};
use anyhow::Result;
use modeltide::update::Updater;
use modeltide::{platform::*, service::Service, sibling, t, window::*, LOCALE, THEMES};
use serde_json::{json, Value};
use std::{
    mem,
    process::{Child, Command},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};

const TRAY: u32 = WM_APP + 10;
const EVENT: u32 = WM_APP + 11;
const TICK: usize = 1;
const FRAME: usize = 2;
const LEAVE: usize = 3;
const PRESETS: [u32; 5] = [5, 15, 30, 60, 120];
const STYLES: [&str; 3] = ["dark", "light", "violet"];

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_CLOSE => PostQuitMessage(0),
        WM_MEASUREITEM => return crate::menu::measure(l),
        WM_DRAWITEM => return crate::menu::draw(l),
        TRAY => {
            PostMessageW(hwnd, EVENT, l as usize, 0);
        }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEMOVE => {
            PostMessageW(hwnd, EVENT, msg as usize, l);
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}
unsafe fn is_codex(hwnd: HWND) -> bool {
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
        return false;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    codex(pid)
}
unsafe fn detail_window(child: &Child) -> Option<HWND> {
    let class = wide("ModelTideDetails");
    let mut hwnd = null_mut();
    loop {
        hwnd = FindWindowExW(null_mut(), hwnd, class.as_ptr(), null());
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == child.id() {
            return Some(hwnd);
        }
    }
}
unsafe extern "system" fn find_codex(hwnd: HWND, param: isize) -> i32 {
    if is_codex(hwnd) {
        *(param as *mut HWND) = hwnd;
        0
    } else {
        1
    }
}
pub fn visible(only: bool, usable: bool, active: bool) -> bool {
    !only || (usable && active)
}
fn fill(slot: &mut [u16], text: &str) {
    let bytes = wide(text);
    let n = bytes.len().min(slot.len() - 1);
    slot[..n].copy_from_slice(&bytes[..n]);
    slot[n] = 0;
}
struct Widget<'a> {
    hwnd: HWND,
    target: HWND,
    center: i32,
    top: i32,
    dpi: f32,
    search: Instant,
    svc: &'a Service,
    face: Face,
    cfg: Value,
    tray: NOTIFYICONDATAW,
    detail: Option<Child>,
    detail_hidden: bool,
    updater: Updater,
    error: bool,
    key: String,
    seq: u64,
    expanded: bool,
    leaving: bool,
    animation: bool,
    created: Instant,
    changed: Instant,
    updated: Instant,
    initial: f32,
}
impl Widget<'_> {
    fn label(&self, k: &str) -> &'static str {
        t(self.cfg["language"].as_str().unwrap(), k)
    }
    unsafe fn notice(&mut self, msg: &str) {
        self.tray.uFlags = NIF_INFO;
        fill(&mut self.tray.szInfoTitle, "ModelTide");
        fill(&mut self.tray.szInfo, msg);
        Shell_NotifyIconW(NIM_MODIFY, &self.tray);
    }
    unsafe fn change(&mut self, patch: Value) {
        if let Err(e) = self.svc.settings(&patch) {
            self.notice(&self.svc.error(&e.to_string()))
        }
    }
    unsafe fn open(&mut self, action: &str) {
        if let Some(child) = self.detail.as_mut() {
            if matches!(child.try_wait(), Ok(None)) {
                if let Some(hwnd) = detail_window(child) {
                    if self.detail_hidden {
                        let view = match action {
                            "--settings" => SHOW_SETTINGS,
                            "--interval" => SHOW_INTERVAL,
                            _ => SHOW_USAGE,
                        };
                        AllowSetForegroundWindow(child.id());
                        if PostMessageW(hwnd, OPEN_PANEL, view, 0) != 0 {
                            self.detail_hidden = false;
                            self.hide();
                        }
                    } else {
                        SetForegroundWindow(hwnd);
                    }
                }
                return;
            }
        }
        let mut cmd = Command::new(sibling("ModelTide-Details.exe"));
        if !action.is_empty() {
            cmd.arg(action);
        }
        cmd.arg(format!("--center-x={}", self.center))
            .arg(format!("--top-y={}", self.top))
            .arg(format!("--widget-hwnd={}", self.hwnd as usize))
            .arg(format!("--widget-owner={}", std::process::id()));
        match cmd.spawn() {
            Ok(child) => {
                self.detail = Some(child);
                self.detail_hidden = false;
                self.hide();
            }
            Err(e) => self.notice(&format!("{}: {e}", self.label("detailFailed"))),
        }
    }
    unsafe fn hide(&mut self) {
        if IsWindowVisible(self.hwnd) != 0 {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        if self.face.reveal != 0. || self.expanded {
            self.face.reveal = 0.;
            self.expanded = false;
            self.leaving = false;
            self.face.hover = None;
            KillTimer(self.hwnd, FRAME);
            KillTimer(self.hwnd, LEAVE);
            glass(self.hwnd, None);
            self.dpi = 0.;
        }
    }
    unsafe fn apply_glass(&self) {
        let p = |x| px(x, self.dpi);
        glass(self.hwnd, Some((p(1.), p(2.), p(463.), p(161.), p(71.))));
    }
    unsafe fn draw(&self) -> Result<()> {
        if self.dpi != 0. {
            self.face
                .paint(self.hwnd, self.dpi, &self.cfg, self.error)?
        }
        Ok(())
    }
    unsafe fn follow(&mut self) -> Result<()> {
        if let Some(child) = &mut self.detail {
            if let Some(status) = child.try_wait()? {
                self.detail = None;
                self.detail_hidden = false;
                if !status.success() {
                    self.notice(self.label("detailFailed"))
                }
            } else if !self.detail_hidden {
                return Ok(());
            }
        }
        if !self.target.is_null() && IsWindow(self.target) == 0 {
            self.target = null_mut()
        }
        let front = GetForegroundWindow();
        if self.search <= Instant::now() {
            if is_codex(front) {
                self.target = front
            } else if self.target.is_null() {
                EnumWindows(Some(find_codex), &mut self.target as *mut HWND as isize);
            }
            self.search = Instant::now() + Duration::from_secs(2);
        }
        let usable = !self.target.is_null()
            && IsWindowVisible(self.target) != 0
            && IsIconic(self.target) == 0;
        if !isolated()
            && !visible(
                self.cfg["onlyInCodex"] == true,
                usable,
                front == self.target || front == self.hwnd,
            )
        {
            self.hide();
            return Ok(());
        }
        let anchor = if usable { self.target } else { self.hwnd };
        let bounds = area(MonitorFromWindow(anchor, MONITOR_DEFAULTTONEAREST));
        let dpi = scale(anchor);
        let center = (bounds.left + bounds.right) / 2;
        if self.center != center || self.top != bounds.top || self.dpi != dpi {
            self.center = center;
            self.top = bounds.top;
            self.dpi = dpi;
            let width = px(464., dpi);
            SetWindowPos(
                self.hwnd,
                null_mut(),
                center - width / 2,
                bounds.top,
                width,
                px(164., dpi),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            if self.face.reveal == 1. {
                self.apply_glass()
            }
            self.draw()?;
        }
        if IsWindowVisible(self.hwnd) == 0 {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(())
    }
    unsafe fn snapshot(&mut self) -> Result<()> {
        let mut v = self.svc.snapshot(Some(&self.key));
        let old = self.cfg.clone();
        self.cfg = v["settings"].take();
        let active = v["refreshing"] == true;
        let error = v["error"].is_string();
        let mut dirty = old != self.cfg || self.face.active != active || self.error != error;
        self.error = error;
        self.face.active = active;
        // Showing the layered window can drop WS_EX_TOPMOST without a settings change.
        let topmost = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
        if topmost != (self.cfg["alwaysOnTop"] == true) {
            SetWindowPos(
                self.hwnd,
                if topmost {
                    HWND_NOTOPMOST
                } else {
                    HWND_TOPMOST
                },
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        if !v["usage"].is_null() {
            self.key = v["snapshotKey"].as_str().unwrap().to_string();
            self.face.old = mem::replace(&mut self.face.usage, v["usage"].take());
            self.face.blend = if self.expanded && self.animation {
                0.
            } else {
                1.
            };
            self.updated = Instant::now();
            dirty = true;
        }
        if dirty {
            let usage = &self.face.usage;
            let total = usage["summary"]["total"]
                .as_i64()
                .map(face::number)
                .unwrap_or_else(|| self.label("noUsage").into());
            let tip = format!(
                "ModelTide · {}\n{} · {}\n{}",
                self.label("miniToday"),
                total,
                self.cfg["timezone"].as_str().unwrap(),
                v["error"]
                    .as_str()
                    .or_else(|| usage["coverage"]["message"].as_str())
                    .unwrap_or("")
            );
            fill(&mut self.tray.szTip, &tip);
            self.tray.uFlags = NIF_TIP;
            Shell_NotifyIconW(NIM_MODIFY, &self.tray);
            SetWindowTextW(self.hwnd, wide(self.label("miniTitle")).as_ptr());
            if self.expanded && self.animation {
                SetTimer(self.hwnd, FRAME, 16, None);
            }
            self.draw()?;
        }
        let seq = v["commandSequence"].as_u64().unwrap();
        if seq != self.seq {
            self.seq = seq;
            match v["command"].as_str() {
                Some("quit") => PostQuitMessage(0),
                Some("open") => self.open(""),
                _ => {}
            }
        }
        Ok(())
    }
    unsafe fn pointer(&self) -> (f32, f32) {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        ScreenToClient(self.hwnd, &mut pt);
        (pt.x as f32 / self.dpi, pt.y as f32 / self.dpi)
    }
    unsafe fn expand(&mut self, open: bool) -> Result<()> {
        if self.expanded == open {
            return Ok(());
        }
        if !open {
            glass(self.hwnd, None);
            self.face.hover = None;
        }
        self.expanded = open;
        self.changed = Instant::now();
        self.initial = self.face.reveal;
        SetTimer(self.hwnd, FRAME, 16, None);
        self.animate()
    }
    unsafe fn animate(&mut self) -> Result<()> {
        let ease = |since: Instant, ms: f32| {
            if self.animation {
                1. - (1. - (since.elapsed().as_secs_f32() * 1000. / ms).min(1.)).powi(3)
            } else {
                1.
            }
        };
        let (end, ms) = if self.expanded {
            (1., 265.)
        } else {
            (0., 180.)
        };
        let prev = self.face.reveal;
        self.face.reveal = end + (self.initial - end) * (1. - ease(self.changed, ms));
        self.face.blend = if self.expanded {
            ease(self.updated, 360.)
        } else {
            1.
        };
        self.face.angle = self.created.elapsed().as_secs_f32() * 400. % 360.;
        if self.face.reveal == 1. && prev != 1. {
            self.apply_glass()
        }
        if self.face.reveal == end
            && self.face.blend == 1.
            && !(self.face.active && self.expanded && self.animation)
        {
            KillTimer(self.hwnd, FRAME);
        }
        self.draw()
    }
    unsafe fn hover(&mut self) -> Result<()> {
        if self.dpi == 0. || IsWindowVisible(self.hwnd) == 0 {
            return Ok(());
        }
        let (x, y) = self.pointer();
        let handle = (177.0..287.0).contains(&x) && (0.0..13.0).contains(&y);
        let mut screen = POINT::default();
        GetCursorPos(&mut screen);
        let inside = handle || WindowFromPoint(screen) == self.hwnd;
        if inside {
            self.leaving = false;
            self.expand(true)?;
            let next = Some(face::action(x, y));
            if self.face.hover != next {
                self.face.hover = next;
                self.draw()?;
            }
            SetTimer(self.hwnd, LEAVE, 60, None);
        } else if self.expanded && !self.leaving {
            self.leaving = true;
            SetTimer(self.hwnd, LEAVE, 220, None);
        } else {
            KillTimer(self.hwnd, LEAVE);
            self.leaving = false;
            self.expand(false)?;
        }
        Ok(())
    }
    unsafe fn menu(&mut self) {
        let popup = crate::menu::Menu::new(self.cfg["theme"].as_str().unwrap(), scale(self.hwnd));
        let menu = popup.root;
        let mut items = Vec::<Value>::new();
        let mut option = |sub: HMENU, label: &str, checked: bool, patch: Value| {
            let id = 100 + items.len();
            popup.append(sub, if checked { MF_CHECKED } else { MF_STRING }, id, label);
            items.push(patch);
        };
        let add = |id, k| {
            popup.append(menu, MF_STRING, id, self.label(k));
        };
        let sub = |label: &str| {
            let m = CreatePopupMenu();
            popup.append(menu, MF_POPUP, m as usize, label);
            m
        };
        let sep = || {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        };
        add(1, "open");
        add(2, "refreshStats");
        let intervals = sub(self.label("refreshInterval"));
        for n in PRESETS {
            option(
                intervals,
                &self
                    .label("refreshMinutes")
                    .replace("{minutes}", &n.to_string()),
                self.cfg["refreshIntervalMinutes"] == n,
                json!({"refreshIntervalMinutes":n}),
            );
        }
        popup.append(
            intervals,
            if PRESETS
                .iter()
                .any(|&n| self.cfg["refreshIntervalMinutes"] == n)
            {
                0
            } else {
                MF_CHECKED
            },
            7,
            self.label("customRefresh"),
        );
        sep();
        let themes = sub(self.label("theme"));
        for id in STYLES {
            option(
                themes,
                self.label(THEMES["themes"][id]["label"].as_str().unwrap()),
                self.cfg["theme"] == id,
                json!({"theme":id}),
            );
        }
        for key in ["alwaysOnTop", "onlyInCodex"] {
            option(
                menu,
                self.label(key),
                self.cfg[key] == true,
                json!({(key):self.cfg[key]!=true}),
            );
        }
        let zones = sub(self.label("timezone"));
        let lang = self.cfg["language"].as_str().unwrap();
        for zone in LOCALE["timezones"].as_array().unwrap() {
            let name = format!(
                "{} · {}",
                zone[lang].as_str().unwrap(),
                zone["id"].as_str().unwrap()
            );
            option(
                zones,
                &name,
                self.cfg["timezone"] == zone["id"],
                json!({"timezone":zone["id"]}),
            );
        }
        popup.append(zones, MF_STRING, 3, self.label("moreSettings"));
        let langs = sub(self.label("language"));
        for (id, label) in [("zh-CN", "简体中文"), ("en", "English")] {
            option(langs, label, id == lang, json!({"language":id}));
        }
        for key in ["followCodex", "launchAtLogin"] {
            option(
                menu,
                self.label(key),
                self.cfg[key] == true,
                json!({(key):self.cfg[key]!=true}),
            );
        }
        sep();
        popup.append(
            menu,
            MF_GRAYED,
            0,
            &format!("ModelTide v{}", env!("MODELTIDE_VERSION")),
        );
        popup.append(
            menu,
            if self.updater.busy() {
                MF_GRAYED
            } else {
                MF_STRING
            },
            5,
            &self.updater.label(lang),
        );
        if self.updater.busy() {
            add(6, "cancelUpdate")
        }
        sep();
        add(4, "quit");
        let selected = popup.show(self.hwnd);
        match selected {
            1 => self.open(""),
            2 => self.svc.refresh(),
            3 => self.open("--settings"),
            4 => PostQuitMessage(0),
            5 => self.updater.begin(lang),
            6 => self.updater.cancel(),
            7 => self.open("--interval"),
            n if n >= 100 => self.change(items.swap_remove(n as usize - 100)),
            _ => (),
        }
    }
    unsafe fn events(&mut self, updating: &Signal) -> Result<()> {
        let stopped = Signal::new("-codex-stopped")?;
        self.follow()?;
        self.snapshot()?;
        SetTimer(self.hwnd, TICK, 300, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd == self.hwnd && msg.message == WM_TIMER {
                match msg.wParam {
                    TICK => {
                        if self.svc.stopping() || updating.wait(0) || stopped.wait(0) {
                            break;
                        }
                        self.follow()?;
                        self.snapshot()?;
                        if let Some(text) = self.updater.poll() {
                            self.notice(&text)
                        }
                    }
                    FRAME => self.animate()?,
                    LEAVE => self.hover()?,
                    _ => (),
                }
            } else if msg.hwnd == self.hwnd && msg.message == PANEL_HIDDEN {
                if self
                    .detail
                    .as_ref()
                    .is_some_and(|child| child.id() as usize == msg.wParam)
                {
                    self.detail_hidden = true;
                    self.follow()?;
                    self.snapshot()?;
                }
            } else if msg.message == EVENT {
                match msg.wParam as u32 {
                    WM_MOUSEMOVE => self.hover()?,
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        self.menu();
                        self.snapshot()?;
                    }
                    WM_LBUTTONDBLCLK => self.open(""),
                    WM_LBUTTONUP => {
                        let (x, y) = self.pointer();
                        match face::action(x, y) {
                            Action::Refresh => {
                                self.svc.refresh();
                                self.snapshot()?;
                            }
                            action => self.open(if action == Action::Settings {
                                "--settings"
                            } else {
                                ""
                            }),
                        }
                    }
                    _ => (),
                }
            } else {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }
}
pub(super) fn window_style(cfg: &Value) -> u32 {
    let mut style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    // A watcher-launched window can stay behind Codex even if SetWindowPos succeeds.
    if cfg["alwaysOnTop"] == true {
        style |= WS_EX_TOPMOST;
    }
    style
}

pub fn run(svc: &Service, updating: &Signal) -> Result<()> {
    unsafe {
        let cfg = svc.config();
        let hwnd = create(
            "ModelTideWidget",
            "ModelTide",
            window_style(&cfg),
            Some(proc),
        )?;
        let mut tray = NOTIFYICONDATAW {
            cbSize: mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            hIcon: icon(),
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            ..Default::default()
        };
        fill(&mut tray.szTip, "ModelTide");
        let mut motion = 1i32;
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut motion as *mut i32).cast(),
            0,
        );
        let now = Instant::now();
        let primary = area(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
        let mut widget = Widget {
            hwnd,
            svc,
            face: Face::new()?,
            tray,
            target: null_mut(),
            center: (primary.left + primary.right) / 2,
            top: primary.top,
            dpi: 0.,
            search: now,
            cfg,
            detail: None,
            detail_hidden: false,
            updater: Updater::default(),
            key: String::new(),
            seq: 0,
            error: false,
            expanded: false,
            leaving: false,
            animation: motion != 0,
            created: now,
            changed: now,
            updated: now,
            initial: 0.,
        };
        Shell_NotifyIconW(NIM_ADD, &widget.tray);
        let outcome = widget.events(updating);
        Shell_NotifyIconW(NIM_DELETE, &widget.tray);
        if let Some(child) = &widget.detail {
            if let Some(window) = detail_window(child) {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
        DestroyWindow(hwnd);
        outcome
    }
}
