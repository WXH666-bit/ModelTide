use crate::parser::{iso, State};
use anyhow::{Context, Result};
use chrono::Utc;
use memchr::{memchr_iter, memmem::Finder};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::UNIX_EPOCH,
};

#[derive(Default, Clone, Debug)]
pub struct Coverage {
    pub files: usize,
    pub issues: i64,
    pub first: Option<String>,
    pub last: Option<String>,
}

pub struct Store {
    pub db: Connection,
    pub coverage: Coverage,
    patterns: [Finder<'static>; 3],
}
impl Store {
    pub fn open(database: &Path) -> Result<Self> {
        let db = Connection::open(database)?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA cache_size=-4096; PRAGMA mmap_size=0; PRAGMA busy_timeout=3000;
   CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY, offset INTEGER, size INTEGER, mtime REAL, state TEXT);
   CREATE TABLE IF NOT EXISTS events(key TEXT PRIMARY KEY,session TEXT,timestamp TEXT,model TEXT,input INTEGER,output INTEGER,cached INTEGER,reasoning INTEGER,uncertain INTEGER);
   CREATE INDEX IF NOT EXISTS event_time ON events(timestamp);
   CREATE TABLE IF NOT EXISTS issues(key TEXT PRIMARY KEY, kind TEXT);
   CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY,value TEXT);")?;
        Ok(Self {
            db,
            coverage: Coverage::default(),
            patterns: [
                Finder::new(br#""token_count""#),
                Finder::new(br#""session_meta""#),
                Finder::new(br#""turn_context""#),
            ],
        })
    }
    pub fn scan(&mut self, root: &Path, stop: &AtomicBool) -> Result<()> {
        let mut files = 0;
        for sub in ["sessions", "archived_sessions"] {
            let mut dirs = vec![root.join(sub)];
            while let Some(dir) = dirs.pop() {
                let entries = match fs::read_dir(&dir) {
                    Ok(e) => e,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e.into()),
                };
                for entry in entries {
                    if stop.load(Ordering::Relaxed) {
                        anyhow::bail!("stopped")
                    }
                    let entry = entry?;
                    let ty = entry.file_type()?;
                    let path = entry.path();
                    if ty.is_dir() {
                        dirs.push(path);
                        continue;
                    }
                    if !ty.is_file() || !path.extension().is_some_and(|e| e == "jsonl") {
                        continue;
                    }
                    files += 1;
                    let key = format!("read:{}", path.display());
                    match self.scan_file(&path, stop) {
                        Ok(()) => {
                            self.db
                                .prepare_cached("DELETE FROM issues WHERE key=?")?
                                .execute([key])?;
                        }
                        Err(e) if e.is::<std::io::Error>() => {
                            self.db.execute(
                                "INSERT OR REPLACE INTO issues VALUES(?,'read_error')",
                                [key],
                            )?;
                        }
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        self.coverage=self.db.query_row("SELECT min(timestamp),max(timestamp),coalesce(sum(uncertain),0)+(SELECT count(*) FROM issues) FROM events",[],|r|Ok(Coverage{files,first:r.get(0)?,last:r.get(1)?,issues:r.get(2)?}))?;
        self.db.execute(
            "INSERT OR REPLACE INTO meta VALUES('updatedAt',?)",
            [iso(Utc::now())],
        )?;
        Ok(())
    }
    fn scan_file(&mut self, path: &Path, stop: &AtomicBool) -> Result<()> {
        let meta = path.metadata()?;
        let size = meta.len();
        let mtime = meta.modified()?.duration_since(UNIX_EPOCH)?.as_secs_f64() * 1000.;
        let name = path.to_str().context("invalid path")?;
        let prior = self
            .db
            .prepare_cached("SELECT offset,size,mtime,state FROM files WHERE path=?")?
            .query_row([name], |r| {
                Ok((
                    r.get::<_, u64>(0)?,
                    r.get::<_, u64>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .optional()?;
        let (mut offset, mut state) = match prior {
            Some((pos, old, modified, s)) if pos > 0 && pos <= size => {
                if pos == size && old == size && (modified - mtime).abs() < 0.001 {
                    return Ok(());
                }
                (pos, serde_json::from_str::<State>(&s)?)
            }
            _ => (0, State::default()),
        };
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(offset))?;
        let mut left = size - offset;
        let mut buf = vec![0; 256 * 1024];
        let mut tail = Vec::new();
        let mut oversized = false;
        const LIMIT: usize = 4 * 1024 * 1024;
        while left > 0 && !stop.load(Ordering::Relaxed) {
            let len = buf.len().min(left as usize);
            let n = file.read(&mut buf[..len])?;
            if n == 0 {
                break;
            }
            left -= n as u64;
            let mut start = 0;
            let tx = self.db.transaction()?;
            {
                let mut insert =
                    tx.prepare_cached("INSERT OR IGNORE INTO events VALUES(?,?,?,?,?,?,?,?,?)")?;
                let mut issue = tx.prepare_cached("INSERT OR IGNORE INTO issues VALUES(?,?)")?;
                for end in memchr_iter(b'\n', &buf[..n]) {
                    let fragment = &buf[start..end];
                    start = end + 1;
                    offset += (fragment.len() + tail.len() + 1) as u64;
                    if !oversized {
                        let line = if tail.is_empty() {
                            fragment
                        } else {
                            tail.extend_from_slice(fragment);
                            &tail
                        };
                        if self.patterns.iter().any(|f| f.find(line).is_some()) {
                            let record =
                                serde_json::from_slice(line).map_err(|_| "invalid_json_or_usage");
                            match record.as_ref().map_err(|e| *e).and_then(|r| state.parse(r)) {
                                Ok(Some(e)) => {
                                    let d = e.delta;
                                    insert.execute(params![
                                        e.key,
                                        e.session,
                                        e.timestamp,
                                        e.model,
                                        d.input,
                                        d.output,
                                        d.cached,
                                        d.reasoning,
                                        e.uncertain
                                    ])?;
                                }
                                Ok(None) => {}
                                Err(kind) => {
                                    issue.execute(params![format!("{name}:{offset}"), kind])?;
                                }
                            }
                        }
                    }
                    oversized = false;
                    tail.clear();
                }
                let rest = &buf[start..n];
                if oversized {
                    offset += rest.len() as u64
                } else if tail.len() + rest.len() > LIMIT {
                    issue.execute(params![format!("{name}:{offset}"), "oversized_line"])?;
                    offset += (tail.len() + rest.len()) as u64;
                    oversized = true;
                    tail.clear();
                } else {
                    tail.extend_from_slice(rest)
                }
            }
            // Checkpoint the last complete line in the same transaction as its events.
            if !oversized {
                tx.execute(
                    "INSERT OR REPLACE INTO files VALUES(?,?,?,?,?)",
                    params![name, offset, size, mtime, serde_json::to_string(&state)?],
                )?;
            }
            tx.commit()?;
        }
        Ok(())
    }
}
