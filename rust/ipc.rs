use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader},
    net::windows::named_pipe::{ClientOptions, ServerOptions},
    time::{sleep, timeout},
};

fn name() -> String {
    format!(r"\\.\pipe\{}", crate::identity())
}
async fn read(input: impl AsyncRead + Unpin, limit: u64) -> Result<Value> {
    let mut line = Vec::new();
    BufReader::new(input.take(limit))
        .read_until(b'\n', &mut line)
        .await?;
    ensure!(line.last() == Some(&b'\n'), "Incomplete pipe message");
    Ok(serde_json::from_slice(&line)?)
}
fn line(v: &Value) -> Vec<u8> {
    let mut data = serde_json::to_vec(v).unwrap();
    data.push(b'\n');
    data
}
pub async fn request(method: &str, params: Value) -> Result<Value> {
    timeout(Duration::from_secs(10), async {
        let mut pipe = loop {
            match ClientOptions::new().open(name()) {
                Ok(p) => break p,
                Err(e) if e.raw_os_error() == Some(231) => sleep(Duration::from_millis(15)).await,
                Err(e) => return Err(e).context("请先运行 ModelTide.exe，再查询本机用量。"),
            }
        };
        pipe.write_all(&line(&json!({"method":method,"params":params})))
            .await?;
        let mut reply = read(pipe, 16 * 1024 * 1024).await?;
        if let Some(msg) = reply["error"].as_str() {
            anyhow::bail!("{msg}")
        }
        Ok(reply["result"].take())
    })
    .await?
}
pub async fn listen(service: crate::service::Service) -> Result<()> {
    let mut options = ServerOptions::new();
    options.reject_remote_clients(true);
    let mut next = options.first_pipe_instance(true).create(name())?;
    options.first_pipe_instance(false);
    loop {
        next.connect().await?;
        let mut pipe = next;
        next = options.create(name())?;
        let service = service.clone();
        tokio::spawn(async move {
            let _ = timeout(Duration::from_secs(12), async {
                let incoming = read(&mut pipe, 16384).await?;
                let method = incoming["method"].as_str().unwrap_or("");
                let reply = match service.call(method, &incoming["params"]).await {
                    Ok(result) => json!({"result":result}),
                    Err(e) => json!({"error":service.error(&e.to_string())}),
                };
                pipe.write_all(&line(&reply)).await?;
                Ok::<_, anyhow::Error>(())
            })
            .await;
        });
    }
}
