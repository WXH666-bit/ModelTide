#![windows_subsystem = "windows"]
use anyhow::Result;
use modeltide::{
    arg, ipc,
    platform::*,
    service::{start_watcher, Service},
};
use std::{env, thread, time::Duration};
use tokio::runtime::Builder;

fn main() {
    if let Err(e) = run() {
        if isolated() || arg("--owner-pid=").is_some() {
            eprintln!("{e:#}");
        } else {
            alert(&format!("{e:#}"))
        }
        std::process::exit(1)
    }
}

fn run() -> Result<()> {
    if let Some(encoded) = env::args().skip_while(|v| v != "--apply-update").nth(1) {
        return modeltide::update::install(&encoded);
    }
    let owner = arg("--owner-pid=").and_then(|s| s.parse::<u32>().ok());
    let updating = Signal::new("-updating")?;
    if updating.wait(0) {
        return Ok(());
    }
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let Some(_lock) = single("")? else {
        if owner.is_none() && !env::args().any(|a| a == "--watcher") {
            let _ = runtime.block_on(ipc::request("open", serde_json::Value::Null));
        }
        return Ok(());
    };
    let parent = owner.map(process).transpose()?;
    let (svc, worker) = Service::start(owner)?;
    let server = svc.clone();
    let api = thread::spawn(move || {
        let result = runtime.block_on(async {
            let monitor = async {
                while !server.stopping() {
                    if parent.as_ref().is_some_and(|h| exited(h, 0)) {
                        break;
                    }
                    server.tick();
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                Ok(())
            };
            tokio::select! {result=ipc::listen(server.clone())=>result,result=monitor=>result}
        });
        server.stop();
        result
    });
    let result = if owner.is_some() {
        while !svc.stopping() {
            thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    } else {
        start_watcher(&svc.config()).and_then(|_| widget::run(&svc, &updating))
    };
    svc.stop();
    worker.join().unwrap();
    api.join().unwrap()?;
    result
}
mod face;
mod widget;

mod menu;
