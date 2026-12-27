use modeltide::ipc;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn tools() -> Value {
    let args = json!({"type":"object","properties":{
  "range":{"type":"string","enum":["today","7d","30d","month","custom"]},
  "timezone":{"type":"string"},"model":{"type":"string"},"start":{"type":"string"},"end":{"type":"string"}
 },"additionalProperties":false});
    let read = json!({"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false});
    json!({"tools":[
     {"name":"get_usage_summary","description":"查询本机保留的 Codex Token 用量汇总。缓存属于输入，推理属于输出，不是账单或套餐余额。","inputSchema":args,"annotations":read},
     {"name":"get_usage_breakdown","description":"按模型和时间展示本机 Codex 用量、覆盖范围与缺失记录。支持 today/7d/30d/month/custom。","inputSchema":args,"annotations":read},
     {"name":"open_usage_widget","description":"展开正在运行的 ModelTide 本地用量面板。","inputSchema":{"type":"object","properties":{},"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}}
    ]})
}
async fn dispatch(req: &Value) -> Result<Value, (i32, &'static str)> {
    let params = &req["params"];
    Ok(match req["method"].as_str() {
        Some("initialize") => {
            let version = match params["protocolVersion"].as_str() {
                Some(v @ ("2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25")) => v,
                _ => "2025-11-25",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"modeltide","version":env!("MODELTIDE_VERSION")}})
        }
        Some("ping") => json!({}),
        Some("tools/list") => tools(),
        Some("tools/call") => {
            let name = params["name"].as_str().unwrap_or("");
            let method = match name {
                "get_usage_summary" | "get_usage_breakdown" => "query",
                "open_usage_widget" => "open",
                _ => return Err((-32602, "Unknown tool")),
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if !args.as_object().is_some_and(|obj| {
                obj.iter().all(|(k, v)| {
                    method == "query"
                        && matches!(k.as_str(), "range" | "model" | "start" | "end" | "timezone")
                        && v.is_string()
                })
            }) {
                return Err((-32602, "Invalid arguments"));
            }
            match ipc::request(method, args).await {
                Ok(mut value) => {
                    if name == "get_usage_summary" {
                        for k in ["models", "availableModels", "buckets"] {
                            value.as_object_mut().unwrap().remove(k);
                        }
                    }
                    json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent":value})
                }
                Err(e) => json!({"content":[{"type":"text","text":e.to_string()}],"isError":true}),
            }
        }
        _ => return Err((-32601, "Method not found")),
    })
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    // A directly configured MCP client can hold the installed binary open
    // indefinitely while stdin is idle. Release it before the in-place update.
    if modeltide::sibling("ModelTide.exe").exists() {
        let signal = modeltide::platform::Signal::new("-updating")?;
        std::thread::spawn(move || {
            if signal.wait(u32::MAX) {
                std::process::exit(0)
            }
        });
    }
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let req: Value = match serde_json::from_str(&line?) {
            Ok(v) => v,
            Err(_) => {
                writeln!(
                    out,
                    "{}",
                    json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
                )?;
                continue;
            }
        };
        let Some(id) = req.get("id") else { continue };
        let reply = match dispatch(&req).await {
            Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
            Err((code, message)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
            }
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}
