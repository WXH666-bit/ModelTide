use crate::{
    codex_dir, data_dir,
    parser::iso,
    platform,
    query::{zone, Query},
    sibling,
    store::Store,
    t, LOCALE, THEMES,
};
use anyhow::{ensure, Result};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    process::{self, Command},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
};
use tokio::sync::oneshot;

pub fn preferences(saved: &Value) -> Value {
    let mut cfg = json!({"refreshIntervalMinutes":30,"timezone":"America/Los_Angeles","language":"zh-CN","theme":THEMES["default"],"offset":null,
   "launchAtLogin":false,"followCodex":false,"alwaysOnTop":true,"onlyInCodex":true});
    if let Some(fields) = saved.as_object() {
        for (key, v) in fields {
            if validate(key, v).is_ok() {
                cfg[key] = v.clone()
            }
        }
    }
    cfg
}
fn validate(key: &str, v: &Value) -> Result<()> {
    match key {
        "timezone" => {
            zone(v.as_str().unwrap_or(""))?;
        }
        "theme" => ensure!(
            THEMES["themes"].get(v.as_str().unwrap_or("")).is_some(),
            "invalidTheme"
        ),
        "language" => ensure!(v == "zh-CN" || v == "en", "invalidLanguage"),
        "offset" => ensure!(
            v.is_null() || v["x"].is_number() && v["y"].is_number(),
            "invalidPosition"
        ),
        "refreshIntervalMinutes" => ensure!(
            v.as_u64().is_some_and(|n| (1..=1440).contains(&n)),
            "invalidRefreshInterval"
        ),
        "launchAtLogin" | "followCodex" | "alwaysOnTop" | "onlyInCodex" => {
            ensure!(v.is_boolean(), "unknownMethod")
        }
        _ => (),
    }
    Ok(())
}
type Reply = oneshot::Sender<Result<Value>>;
enum Work {
    Refresh,
    Query(Query, u64, Reply),
    Stop,
}
struct State {
    cfg: Value,
    day: NaiveDate,
    instance: i64,
    version: u64,
    epoch: u64,
    refreshing: bool,
    last: Option<DateTime<Utc>>,
    attempt: Option<DateTime<Utc>>,
    failure: Option<String>,
    common: HashMap<Query, Value>,
    extra: VecDeque<(Query, Value)>,
    command: String,
    sequence: u64,
}
impl State {
    fn timezone(&self) -> &str {
        self.cfg["timezone"].as_str().unwrap()
    }
    fn language(&self) -> &str {
        self.cfg["language"].as_str().unwrap()
    }
    fn version(&self) -> String {
        format!("{}:{}:{}", self.instance, self.version, self.epoch)
    }
    fn next(&self) -> Option<DateTime<Utc>> {
        let last = if self.failure.is_some() {
            self.attempt
        } else {
            self.last
        };
        last.map(|t| t + Duration::minutes(self.cfg["refreshIntervalMinutes"].as_i64().unwrap()))
    }
    fn status(&self) -> Value {
        json!({"statisticsVersion":self.version(),"refreshing":self.refreshing,"lastRefreshAt":self.last.map(iso),"nextRefreshAt":self.next().map(iso)})
    }
    fn localize(&self, mut value: Value) -> Value {
        let cov = &mut value["coverage"];
        let (key, count) = match cov["state"].as_str() {
            Some("partial") => ("coveragePartial", &cov["issues"]),
            Some("indexing") => ("coverageIndexing", &cov["processedFiles"]),
            _ => ("coverageAvailable", &Value::Null),
        };
        cov["message"] = json!(t(self.language(), key).replace("{count}", &count.to_string()));
        value
    }
    fn cached(&self, q: &Query) -> Option<Value> {
        self.common
            .get(q)
            .or_else(|| self.extra.iter().find(|(k, _)| k == q).map(|(_, v)| v))
            .cloned()
    }
    fn invalidate(&mut self, day: NaiveDate) {
        self.day = day;
        self.epoch += 1;
        self.common.clear();
        self.extra.clear();
    }
}
#[derive(Clone)]
pub struct Service {
    state: Arc<Mutex<State>>,
    tx: mpsc::Sender<Work>,
    stop: Arc<AtomicBool>,
    owner: Option<u32>,
}
impl Service {
    pub fn start(owner: Option<u32>) -> Result<(Self, thread::JoinHandle<()>)> {
        fs::create_dir_all(data_dir())?;
        let cfg = preferences(&platform::read_settings()?);
        if owner.is_none() {
            platform::startup(cfg["launchAtLogin"] == true)?;
        }
        let now = Utc::now();
        let day = now
            .with_timezone(&zone(cfg["timezone"].as_str().unwrap())?)
            .date_naive();
        let (tx, rx) = mpsc::channel();
        let mut store = Store::open(&data_dir().join("usage.sqlite"))?;
        let service = Self {
            tx,
            stop: Arc::new(AtomicBool::new(false)),
            owner,
            state: Arc::new(Mutex::new(State {
                cfg,
                day,
                instance: now.timestamp_millis(),
                version: 0,
                epoch: 0,
                refreshing: false,
                last: None,
                attempt: None,
                failure: None,
                common: HashMap::new(),
                extra: VecDeque::new(),
                command: String::new(),
                sequence: 0,
            })),
        };
        let worker = service.clone();
        let handle = thread::Builder::new()
            .name("usage-index".into())
            .spawn(move || {
                while let Ok(work) = rx.recv() {
                    if worker.stopping() {
                        break;
                    }
                    match work {
                        Work::Refresh => {
                            if let Err(e) = worker.publish(&mut store) {
                                let mut s = worker.state.lock().unwrap();
                                s.refreshing = false;
                                s.failure = Some(e.to_string());
                            }
                        }
                        Work::Query(q, version, reply) => {
                            let result = store.query(&q).map(|mut result| {
                                let mut s = worker.state.lock().unwrap();
                                result["updatedAt"] = json!(s.last.map(iso));
                                if s.version == version && !s.refreshing {
                                    if s.extra.len() == 6 {
                                        s.extra.pop_front();
                                    }
                                    s.extra.push_back((q, result.clone()));
                                }
                                s.localize(result)
                            });
                            let _ = reply.send(result);
                        }
                        Work::Stop => break,
                    }
                }
            })?;
        service.refresh();
        Ok((service, handle))
    }
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.tx.send(Work::Stop);
    }
    pub fn config(&self) -> Value {
        self.state.lock().unwrap().cfg.clone()
    }
    pub fn error(&self, msg: &str) -> String {
        if LOCALE["messages"]["en"].get(msg).is_some() {
            t(self.state.lock().unwrap().language(), msg).into()
        } else {
            msg.into()
        }
    }
    fn schedule(&self, s: &mut State, force: bool) {
        self.schedule_at(s, force, Utc::now())
    }
    fn schedule_at(&self, s: &mut State, force: bool, now: DateTime<Utc>) {
        let day = now.with_timezone(&zone(s.timezone()).unwrap()).date_naive();
        let changed = s.day != day;
        if changed {
            s.invalidate(day)
        }
        if !self.stopping()
            && !s.refreshing
            && (force || changed || s.next().is_none_or(|due| due <= now))
        {
            s.refreshing = true;
            s.attempt = Some(now);
            let _ = self.tx.send(Work::Refresh);
        }
    }
    pub fn tick(&self) {
        self.schedule(&mut self.state.lock().unwrap(), false)
    }
    pub fn refresh(&self) {
        self.schedule(&mut self.state.lock().unwrap(), true)
    }
    fn publish(&self, store: &mut Store) -> Result<()> {
        store.scan(&codex_dir(), &self.stop)?;
        // A concurrent day/timezone change invalidates the labels, not the file scan.
        while !self.stopping() {
            let (epoch, timezone) = {
                let s = self.state.lock().unwrap();
                (s.epoch, s.timezone().to_owned())
            };
            let now = Utc::now();
            let mut common = HashMap::new();
            for range in ["today", "7d", "30d"] {
                let q = Query::new(&json!({"range":range}), now, &timezone)?;
                let value = store.query(&q)?;
                common.insert(q, value);
            }
            let mut s = self.state.lock().unwrap();
            let completed = Utc::now();
            let tz = zone(&timezone)?;
            if s.epoch != epoch
                || now.with_timezone(&tz).date_naive() != completed.with_timezone(&tz).date_naive()
            {
                continue;
            }
            for v in common.values_mut() {
                v["updatedAt"] = json!(iso(completed))
            }
            s.common = common;
            s.extra.clear();
            s.day = completed.with_timezone(&tz).date_naive();
            s.last = Some(completed);
            s.version += 1;
            s.refreshing = false;
            s.failure = None;
            break;
        }
        Ok(())
    }
    async fn query(&self, params: &Value) -> Result<Value> {
        let rx = {
            let s = self.state.lock().unwrap();
            let q = Query::new(params, Utc::now(), s.timezone())?;
            if let Some(v) = s.cached(&q) {
                return Ok(s.localize(v));
            }
            if s.refreshing || s.last.is_none() {
                return Ok(s.localize(q.placeholder()));
            }
            if let Some(e) = &s.failure {
                anyhow::bail!("{e}")
            }
            let (tx, rx) = oneshot::channel();
            self.tx
                .send(Work::Query(q, s.version, tx))
                .map_err(|_| anyhow::anyhow!("stopped"))?;
            rx
        };
        rx.await?
    }
    pub fn settings(&self, params: &Value) -> Result<Value> {
        let mut s = self.state.lock().unwrap();
        let mut cfg = s.cfg.clone();
        let startup = params.get("launchAtLogin").is_some() || params.get("followCodex").is_some();
        ensure!(!startup || self.owner.is_none(), "startupNative");
        if let Some(fields) = params.as_object() {
            for (key, v) in fields {
                if cfg.get(key).is_some() {
                    validate(key, v)?;
                    cfg[key] = v.clone();
                }
            }
        }
        let changed = cfg["timezone"] != s.cfg["timezone"];
        let tmp = data_dir().join("settings.json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&cfg)?)?;
        fs::rename(tmp, data_dir().join("settings.json"))?;
        s.cfg = cfg.clone();
        if changed {
            let day = Utc::now().with_timezone(&zone(s.timezone())?).date_naive();
            s.invalidate(day);
        }
        self.schedule(&mut s, changed);
        if startup {
            platform::startup(cfg["launchAtLogin"] == true)?;
            start_watcher(&cfg)?
        }
        Ok(cfg)
    }
    pub fn snapshot(&self, key: Option<&str>) -> Value {
        let s = self.state.lock().unwrap();
        let mut out = s.status();
        let snapshot_key = format!("{}:{}:{}", s.version(), s.timezone(), s.language());
        if key != Some(snapshot_key.as_str()) {
            let q = Query::new(&Value::Null, Utc::now(), s.timezone()).unwrap();
            out["usage"] = s.localize(s.cached(&q).unwrap_or_else(|| q.placeholder()));
        } else {
            out["usage"] = Value::Null
        }
        out["snapshotKey"] = json!(snapshot_key);
        out["settings"] = s.cfg.clone();
        out["command"] = json!(s.command);
        out["commandSequence"] = json!(s.sequence);
        if let Some(e) = &s.failure {
            out["error"] = json!(format!("{}: {e}", t(s.language(), "readFailed")))
        }
        out
    }
    pub async fn call(&self, method: &str, p: &Value) -> Result<Value> {
        match method {
            "query" => self.query(p).await,
            "snapshot" => Ok(self.snapshot(p["snapshotKey"].as_str())),
            "state" | "health" | "refresh" => {
                if method == "refresh" {
                    self.refresh()
                }
                let s = self.state.lock().unwrap();
                let mut v = s.status();
                match method {
                    "state" => {
                        v["settings"] = s.cfg.clone();
                        v["attached"] = json!(self.owner.is_none());
                        v["expanded"] = json!(true);
                    }
                    "health" => {
                        v["ready"] = json!(true);
                        v["indexing"] = json!(s.refreshing);
                        v["pid"] = json!(process::id());
                        v["ownerPid"] = json!(self.owner.unwrap_or_else(process::id));
                        v["memory"] = json!({"rss":platform::rss()});
                    }
                    _ => v["accepted"] = json!(true),
                }
                if let Some(e) = &s.failure {
                    v["error"] = json!(e)
                }
                Ok(v)
            }
            "settings" => self.settings(p),
            "reset" | "open" | "quit" => {
                if method == "reset" {
                    self.settings(&json!({"offset":null}))?;
                }
                let mut s = self.state.lock().unwrap();
                s.sequence += 1;
                s.command = method.into();
                Ok(match method {
                    "open" => json!({"opened":true}),
                    "quit" => json!({"quitting":true}),
                    _ => json!({"reset":true}),
                })
            }
            "shutdown"
                if self.owner.is_some() && p["ownerPid"].as_u64() == self.owner.map(u64::from) =>
            {
                self.stop();
                Ok(json!({"stopping":true}))
            }
            _ => anyhow::bail!("unknownMethod"),
        }
    }
}
pub fn start_watcher(cfg: &Value) -> Result<()> {
    if (cfg["launchAtLogin"] == true || cfg["followCodex"] == true)
        && !platform::running("-watcher")
    {
        Command::new(sibling("ModelTide-Watcher.exe")).spawn()?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/refresh.rs"]
mod tests;
