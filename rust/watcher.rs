#![windows_subsystem = "windows"]
use anyhow::Result;
use modeltide::{platform::*, sibling};
use std::{env, path::PathBuf, process::Command};

fn has_codex() -> Result<bool> {
    let stub = env::var_os("MODELTIDE_TEST_CODEX_EXE")
        .filter(|_| isolated())
        .map(PathBuf::from);
    let mut found = false;
    visit_processes(|name, pid| {
        let candidate = if let Some(s) = &stub {
            s.file_name().is_some_and(|f| f.eq_ignore_ascii_case(name))
        } else {
            name.eq_ignore_ascii_case("Codex.exe") || name.eq_ignore_ascii_case("ChatGPT.exe")
        };
        found = candidate && codex(pid);
        found
    })?;
    Ok(found)
}
fn main() -> Result<()> {
    if env::args().any(|a| a == "--sync-startup") {
        return startup(read_settings()?["launchAtLogin"] == true);
    }
    let Some(_lock) = single("-watcher")? else {
        return Ok(());
    };
    let update = Signal::new("-updating")?;
    let stopped = Signal::new("-codex-stopped")?;
    let (mut previous, mut pending) = (false, false);
    while !update.wait(0) {
        if let Ok(cfg) = read_settings() {
            if cfg["followCodex"] != true {
                stopped.set(false);
                previous = false;
                pending = false;
                if cfg["launchAtLogin"] != true {
                    break;
                }
            } else if let Ok(live) = has_codex() {
                if !live {
                    stopped.set(true);
                    pending = false;
                } else {
                    pending |= !previous;
                    // Let an old owner finish closing its database before a rapid reopen.
                    if pending && (!stopped.wait(0) || !running("")) {
                        stopped.set(false);
                        if running("")
                            || Command::new(sibling("ModelTide.exe"))
                                .arg("--watcher")
                                .spawn()
                                .is_ok()
                        {
                            pending = false
                        }
                    }
                }
                previous = live;
            }
        }
        if update.wait(2000) {
            break;
        }
    }
    Ok(())
}
