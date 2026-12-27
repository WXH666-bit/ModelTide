use crate::{data_dir, identity, sibling};
use anyhow::{ensure, Result};
use serde_json::Value;
use std::{
    env,
    ffi::OsStr,
    fs, io, mem,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Registry::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
pub fn string(v: &[u16]) -> String {
    String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(v.len())])
}
pub fn alert(text: &str) {
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide(text).as_ptr(),
            wide("ModelTide").as_ptr(),
            MB_ICONWARNING,
        );
    }
}
fn named(suffix: &str) -> Vec<u16> {
    wide(format!("Local\\{}{suffix}", identity()))
}
fn owned(h: HANDLE) -> io::Result<OwnedHandle> {
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        Err(io::Error::last_os_error())
    } else {
        Ok(unsafe { OwnedHandle::from_raw_handle(h) })
    }
}
pub fn single(suffix: &str) -> io::Result<Option<OwnedHandle>> {
    unsafe {
        let handle = owned(CreateMutexW(ptr::null(), 0, named(suffix).as_ptr()))?;
        Ok((GetLastError() != ERROR_ALREADY_EXISTS).then_some(handle))
    }
}
pub fn running(suffix: &str) -> bool {
    unsafe {
        owned(OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE,
            0,
            named(suffix).as_ptr(),
        ))
        .is_ok()
    }
}
pub struct Signal(OwnedHandle);
impl Signal {
    pub fn new(suffix: &str) -> io::Result<Self> {
        Ok(Self(owned(unsafe {
            CreateEventW(ptr::null(), 1, 0, named(suffix).as_ptr())
        })?))
    }
    pub fn set(&self, on: bool) {
        unsafe {
            if on {
                SetEvent(self.0.as_raw_handle());
            } else {
                ResetEvent(self.0.as_raw_handle());
            }
        }
    }
    pub fn wait(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), ms) == WAIT_OBJECT_0 }
    }
}
pub fn rss() -> usize {
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS::default();
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut c,
            mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        );
        c.WorkingSetSize
    }
}
pub fn process(pid: u32) -> io::Result<OwnedHandle> {
    owned(unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    })
}
pub fn exited(handle: &OwnedHandle, ms: u32) -> bool {
    unsafe { WaitForSingleObject(handle.as_raw_handle(), ms) == WAIT_OBJECT_0 }
}
pub fn image_path(h: &OwnedHandle) -> Option<PathBuf> {
    let mut path = [0u16; 2048];
    let mut n = path.len() as u32;
    if unsafe { QueryFullProcessImageNameW(h.as_raw_handle(), 0, path.as_mut_ptr(), &mut n) } == 0 {
        return None;
    }
    Some(PathBuf::from(string(&path[..n as usize])))
}
pub fn visit_processes(mut f: impl FnMut(&str, u32) -> bool) -> io::Result<()> {
    unsafe {
        let snap = owned(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0))?;
        let mut e = PROCESSENTRY32W {
            dwSize: mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap.as_raw_handle(), &mut e);
        while ok != 0 {
            if f(&string(&e.szExeFile), e.th32ProcessID) {
                break;
            }
            ok = Process32NextW(snap.as_raw_handle(), &mut e);
        }
    }
    Ok(())
}
pub fn codex(pid: u32) -> bool {
    let Some(path) = process(pid).ok().and_then(|h| image_path(&h)) else {
        return false;
    };
    if isolated() {
        if let Some(stub) = env::var_os("MODELTIDE_TEST_CODEX_EXE") {
            return path == Path::new(&stub);
        }
    }
    let path = path.to_string_lossy().to_ascii_lowercase();
    path.contains("\\openai.codex_")
        && (path.ends_with("\\app\\codex.exe") || path.ends_with("\\app\\chatgpt.exe"))
}
pub fn isolated() -> bool {
    env::var_os("MODELTIDE_DATA_DIR").is_some_and(|v| !v.is_empty())
        && env::var("MODELTIDE_TEST_STANDALONE").as_deref() == Ok("1")
}
pub fn read_settings() -> Result<Value> {
    let path = data_dir().join("settings.json");
    match fs::read_to_string(path) {
        Ok(s) => Ok(serde_json::from_str(s.trim_start_matches('\u{feff}'))?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(serde_json::json!({})),
        Err(e) => Err(e.into()),
    }
}
pub fn startup(enabled: bool) -> Result<()> {
    let key = if env::var_os("MODELTIDE_DATA_DIR").is_some() {
        if !isolated() || env::var("MODELTIDE_TEST_STARTUP_REGISTRY").as_deref() != Ok("1") {
            return Ok(());
        }
        format!("Software\\ModelTide\\Tests\\{}", identity())
    } else {
        r"Software\Microsoft\Windows\CurrentVersion\Run".to_string()
    };
    let key = wide(key);
    unsafe {
        let mut h = ptr::null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            ptr::null(),
            0,
            KEY_SET_VALUE,
            ptr::null(),
            &mut h,
            ptr::null_mut(),
        );
        ensure!(
            status == 0,
            "{}",
            io::Error::from_raw_os_error(status as i32)
        );
        let watcher = wide("ModelTideWatcher");
        let status = if enabled {
            let exe = wide(format!(
                "\"{}\"",
                sibling("ModelTide-Watcher.exe").display()
            ));
            RegSetValueExW(
                h,
                watcher.as_ptr(),
                0,
                REG_SZ,
                exe.as_ptr().cast(),
                (exe.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(h, watcher.as_ptr())
        };
        let legacy = RegDeleteValueW(h, wide("ModelTide").as_ptr());
        RegCloseKey(h);
        for s in [status, legacy] {
            ensure!(
                s == 0 || s == ERROR_FILE_NOT_FOUND,
                "{}",
                io::Error::from_raw_os_error(s as i32)
            )
        }
    }
    Ok(())
}
