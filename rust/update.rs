use crate::{identity, platform::*, sibling, t};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{Client, Response};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::null_mut,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::Storage::FileSystem::*;

const VERSION: &str = env!("MODELTIDE_VERSION");
const LATEST: &str = "https://api.github.com/repos/WXH666-bit/ModelTide/releases/latest";
const INVALID: &str = "updateInvalidRelease";
const MISMATCH: &str = "updateHashMismatch";
const TARGET: &str = "updateInvalidTarget";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub name: String,
    pub size: u64,
    url: String,
    checksums: String,
}
pub fn newer(candidate: &str, current: &str) -> Result<bool> {
    let v = Version::parse(candidate).context(INVALID)?;
    ensure!(v.pre.is_empty() && v.build.is_empty(), INVALID);
    Ok(v > Version::parse(current)?)
}
pub fn release(v: &Value, current: &str) -> Result<Option<Release>> {
    ensure!(v["draft"] == false && v["prerelease"] == false, INVALID);
    let tag = v["tag_name"].as_str().context(INVALID)?;
    let version = tag.strip_prefix('v').context(INVALID)?;
    if !newer(version, current)? {
        return Ok(None);
    }
    let prefix = format!("https://github.com/WXH666-bit/ModelTide/releases/download/{tag}/");
    let asset = |name: &str| -> Result<(String, u64)> {
        let mut items = v["assets"]
            .as_array()
            .context(INVALID)?
            .iter()
            .filter(|a| a["name"] == name);
        let a = items.next().context(INVALID)?;
        let url = format!("{prefix}{name}");
        ensure!(
            items.next().is_none() && a["state"] == "uploaded" && a["browser_download_url"] == url,
            INVALID
        );
        Ok((url, a["size"].as_u64().context(INVALID)?))
    };
    let name = format!("ModelTide-{version}-Setup-x64.exe");
    let (url, size) = asset(&name)?;
    let (checksums, _) = asset("SHA256SUMS.txt")?;
    ensure!((1..=512 * 1024 * 1024).contains(&size), INVALID);
    Ok(Some(Release {
        version: version.into(),
        name,
        size,
        url,
        checksums,
    }))
}
pub fn checksum(text: &str, name: &str) -> Result<String> {
    let mut selected = None;
    for line in text.lines() {
        let Some((hash, path)) = line.trim().split_once(char::is_whitespace) else {
            continue;
        };
        if path.trim_start().trim_start_matches('*') != name {
            continue;
        }
        ensure!(
            selected.is_none() && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
            MISMATCH
        );
        selected = Some(hash.to_ascii_lowercase());
    }
    selected.context(MISMATCH)
}
fn hash_file(path: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}
async fn get(client: &Client, url: &str) -> Result<Response> {
    let r = client.get(url).send().await?;
    ensure!(!matches!(r.status().as_u16(), 403 | 429), "updateRateLimit");
    Ok(r.error_for_status()?)
}
async fn text(client: &Client, url: &str, limit: usize) -> Result<String> {
    let mut response = get(client, url).await?;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(data.len() + chunk.len() <= limit, INVALID);
        data.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8(data)?
        .trim_start_matches('\u{feff}')
        .into())
}
struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
async fn download(
    client: &Client,
    r: &Release,
    dir: &Path,
    progress: &AtomicU64,
) -> Result<(PathBuf, String)> {
    let hash = checksum(&text(client, &r.checksums, 65536).await?, &r.name)?;
    let mut response = get(client, &r.url).await?;
    ensure!(
        response.content_length().is_none_or(|n| n == r.size),
        "updateIncomplete"
    );
    fs::create_dir_all(dir)?;
    let file = dir.join(&r.name);
    let partial = Partial(dir.join(format!("{}.download", r.name)));
    let mut dst = File::create(&partial.0)?;
    let mut count = 0;
    while let Some(chunk) = response.chunk().await? {
        count += chunk.len() as u64;
        ensure!(count <= r.size, "updateIncomplete");
        dst.write_all(&chunk)?;
        progress.store(count * 100 / r.size, Ordering::Relaxed);
    }
    drop(dst);
    ensure!(count == r.size, "updateIncomplete");
    ensure!(hash_file(&partial.0)? == hash, MISMATCH);
    fs::rename(&partial.0, &file)?;
    Ok((file, hash))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Plan {
    installer: PathBuf,
    sha256: String,
    directory: PathBuf,
    identity: String,
    language: String,
    version: String,
    collector_pid: u32,
}
pub fn arguments(dir: &Path) -> Result<String> {
    let path = dir.to_string_lossy();
    ensure!(
        dir.is_absolute() && !path.contains(['"', '\r', '\n']),
        TARGET
    );
    Ok(format!("/S /UPDATE /D={}", path.trim_end_matches('\\')))
}
fn product_version(path: &Path) -> Result<String> {
    unsafe {
        let path = wide(path);
        let n = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        ensure!(n > 0, TARGET);
        let mut data = vec![0u8; n as usize];
        ensure!(
            GetFileVersionInfoW(path.as_ptr(), 0, n, data.as_mut_ptr().cast()) != 0,
            TARGET
        );
        let mut out = null_mut();
        let mut size = 0;
        let key = wide(r"\StringFileInfo\000004b0\ProductVersion");
        ensure!(
            VerQueryValueW(data.as_ptr().cast(), key.as_ptr(), &mut out, &mut size) != 0,
            TARGET
        );
        Ok(string(std::slice::from_raw_parts(
            out as *const u16,
            size as usize,
        )))
    }
}
pub fn install(encoded: &str) -> Result<()> {
    let p: Plan = serde_json::from_slice(&STANDARD.decode(encoded)?)?;
    let exe = p.directory.join("ModelTide.exe");
    let name = format!("ModelTide-{}-Setup-x64.exe", p.version);
    ensure!(
        p.identity == identity()
            && exe.is_file()
            && p.installer.file_name().is_some_and(|s| s == name.as_str()),
        TARGET
    );
    let args = arguments(&p.directory)?;
    ensure!(hash_file(&p.installer)? == p.sha256, MISMATCH);
    let Some(_lock) = single("-installer")? else {
        anyhow::bail!(TARGET)
    };
    let updating = Signal::new("-updating")?;
    let mut owned = Vec::new();
    visit_processes(|name, pid| {
        if pid != std::process::id()
            && (pid == p.collector_pid
                || matches!(
                    name,
                    "ModelTide.exe"
                        | "ModelTide-Details.exe"
                        | "ModelTide-Watcher.exe"
                        | "modeltide-mcp.exe"
                        | "node.exe"
                ))
        {
            if let Ok(h) = process(pid) {
                if image_path(&h).is_some_and(|path| path.starts_with(&p.directory)) {
                    owned.push(h)
                }
            }
        }
        false
    })?;
    updating.set(true);
    let outcome = (|| -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(35);
        for handle in owned {
            ensure!(
                exited(
                    &handle,
                    deadline
                        .saturating_duration_since(Instant::now())
                        .as_millis() as u32
                ),
                "updateCloseFailed"
            )
        }
        let status = Command::new(&p.installer).raw_arg(args).status()?;
        ensure!(
            status.success() && product_version(&exe)? == p.version,
            "updateInstallFailed"
        );
        Ok(())
    })();
    updating.set(false);
    Command::new(exe).spawn().context("updateRestartFailed")?;
    if outcome.is_ok() {
        for _ in 0..4 {
            if fs::remove_file(&p.installer).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(500))
        }
    }
    outcome.map_err(|e| anyhow::anyhow!("{}\n{}", t(&p.language, "updateFailed"), e))
}
async fn operation(
    selected: Option<Release>,
    lang: &str,
    progress: &AtomicU64,
) -> Result<Option<Release>> {
    let http = Client::builder()
        .user_agent(format!("ModelTide/{VERSION}"))
        .https_only(true)
        .build()?;
    if let Some(r) = selected {
        let dir = PathBuf::from(env::var_os("LOCALAPPDATA").context(TARGET)?)
            .join("ModelTide/updates")
            .join(&r.version);
        let (installer, sha256) = download(&http, &r, &dir, progress).await?;
        let helper = dir.join("ModelTide-Update.exe");
        fs::copy(env::current_exe()?, &helper)?;
        let plan = Plan {
            installer,
            sha256,
            directory: sibling("ModelTide.exe").parent().unwrap().into(),
            identity: identity(),
            language: lang.into(),
            version: r.version,
            collector_pid: std::process::id(),
        };
        Command::new(helper)
            .current_dir(dir)
            .arg("--apply-update")
            .arg(STANDARD.encode(serde_json::to_vec(&plan)?))
            .spawn()?;
        Ok(None)
    } else {
        let body = text(&http, LATEST, 1024 * 1024).await?;
        release(&serde_json::from_str(&body)?, VERSION)
    }
}
#[derive(Default)]
pub struct Updater {
    selected: Option<Release>,
    progress: Arc<AtomicU64>,
    pending: Option<mpsc::Receiver<Result<Option<Release>>>>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    lang: String,
}
impl Updater {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn label(&self, lang: &str) -> String {
        match (self.busy(), &self.selected) {
            (true, None) => t(lang, "checkingUpdate").into(),
            (false, None) => t(lang, "checkUpdates").into(),
            (true, Some(_)) => format!(
                "{} {}%",
                t(lang, "downloadingUpdate"),
                self.progress.load(Ordering::Relaxed)
            ),
            (false, Some(v)) => format!("{} v{}", t(lang, "installUpdate"), v.version),
        }
    }
    pub fn begin(&mut self, lang: &str) {
        if self.busy() {
            return;
        }
        self.lang = lang.to_owned();
        let selected = self.selected.clone();
        let lang = self.lang.clone();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let (stop, cancel) = tokio::sync::oneshot::channel();
        self.stop = Some(stop);
        let progress = self.progress.clone();
        progress.store(0, Ordering::Relaxed);
        thread::spawn(move || {
            let limit = Duration::from_secs(if selected.is_some() { 1200 } else { 30 });
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(anyhow::Error::from)
                .and_then(|rt| {
                    rt.block_on(async {
                        tokio::select! {
                         outcome=operation(selected,&lang,&progress)=>outcome,
                         _=tokio::time::sleep(limit)=>anyhow::bail!("updateTimedOut"),
                         _=cancel=>anyhow::bail!("updateCancelled"),
                        }
                    })
                });
            let _ = tx.send(result);
        });
    }
    pub fn cancel(&mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
    }
    pub fn poll(&mut self) -> Option<String> {
        let result = self.pending.as_ref()?.try_recv().ok()?;
        self.pending = None;
        self.stop = None;
        let lang = &self.lang;
        Some(match result {
            Err(e) => {
                let key = e.to_string();
                if crate::LOCALE["messages"][lang].get(&key).is_some() {
                    t(lang, &key).into()
                } else {
                    format!("{}\n{e}", t(lang, "updateFailed"))
                }
            }
            Ok(Some(r)) => {
                let msg = format!(
                    "{} v{}\n{}",
                    t(lang, "updateAvailable"),
                    r.version,
                    t(lang, "updateTrayHint")
                );
                self.selected = Some(r);
                msg
            }
            Ok(None) => t(
                lang,
                if self.selected.is_some() {
                    "installingUpdate"
                } else {
                    "upToDate"
                },
            )
            .into(),
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/update.rs"]
mod tests;
