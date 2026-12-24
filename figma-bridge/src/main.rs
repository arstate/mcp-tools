mod mcp;
mod relay;
mod relay_client;
mod tools;
mod util;

use std::sync::Arc;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::Mutex;
use tokio::task::JoinSet;

use crate::mcp::{err_reply, McpServer, SERVER_NAME, SERVER_VERSION};
use crate::util::{log_stderr, RELAY_ADDR};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--relay") => {
            let addr = args.get(1).map(String::as_str).unwrap_or(RELAY_ADDR);
            if let Err(e) = relay::run_relay_daemon(addr).await {
                eprintln!("[relay] fatal: {e}");
                std::process::exit(1);
            }
        }
        Some("--call") => {
            let method = match args.get(1) {
                Some(m) if !m.trim().is_empty() => m.as_str(),
                _ => {
                    eprintln!("usage: figma-bridge-mcp --call <method> [json-params]");
                    std::process::exit(2);
                }
            };
            let params: Value = match args.get(2) {
                Some(raw) => match serde_json::from_str(raw) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("invalid JSON params: {e}");
                        std::process::exit(2);
                    }
                },
                None => json!({}),
            };
            let relay = relay_client::RelayClient::new();
            match relay.call_plugin(method, params).await {
                Ok(v) => {
                    println!("{}", serde_json::to_string_pretty(&v).unwrap_or_else(|_| v.to_string()));
                }
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        Some("--exec") => {
            let code = match args.get(1).map(String::as_str) {
                Some("-f") => match args.get(2) {
                    Some(path) => match std::fs::read_to_string(path) {
                        Ok(s) => s,
                        Err(e) => {
                            eprintln!("failed to read {path}: {e}");
                            std::process::exit(1);
                        }
                    },
                    None => {
                        eprintln!("usage: figma-bridge-mcp --exec -f <file>");
                        std::process::exit(2);
                    }
                },
                Some(_) => args[1..].join(" "),
                None => {
                    eprintln!("usage: figma-bridge-mcp --exec <code | -f file>");
                    std::process::exit(2);
                }
            };
            let relay = relay_client::RelayClient::new();
            match relay.exec(&code).await {
                Ok(v) => {
                    let out = v.get("value").unwrap_or(&v);
                    println!("{}", serde_json::to_string_pretty(out).unwrap_or_else(|_| out.to_string()));
                }
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        Some("--self-check") => {
            run_self_check();
        }
        Some("--smoke") => {
            if let Err(e) = run_smoke().await {
                eprintln!("smoke failed: {e}");
                std::process::exit(1);
            }
        }
        Some("--version") | Some("-V") => {
            println!("{SERVER_NAME} {SERVER_VERSION}");
        }
        Some("--help") | Some("-h") => {
            println!(
                "{SERVER_NAME} {SERVER_VERSION}\n\
                 Usage:\n  \
                 figma-bridge-mcp              Run MCP JSON-RPC server over stdio\n  \
                 figma-bridge-mcp --relay      Run local WebSocket relay on {RELAY_ADDR}\n  \
                 figma-bridge-mcp --call <method> [json] Call a plugin method directly via relay\n  \
                 figma-bridge-mcp --exec <code|-f file>  Execute JS in Figma Plugin API via relay\n  \
                 figma-bridge-mcp --self-check Verify binary, tools, OS paths, and relay config\n  \
                 figma-bridge-mcp --smoke      Run internal MCP initialize/list/get_guide smoke test"
            );
        }
        _ => {
            run_stdio_server().await;
        }
    }
}

fn run_self_check() {
    let srv = McpServer::from_env();
    let specs = srv.tool_specs();
    println!("{SERVER_NAME} v{SERVER_VERSION}");
    println!("  os={} arch={}", std::env::consts::OS, std::env::consts::ARCH);
    println!("  relay=ws://{RELAY_ADDR} (paths: /plugin, /server)");
    println!("  log={}", relay_client::default_relay_log_path().map(|p| p.display().to_string()).unwrap_or_else(|| "(disabled)".to_string()));
    println!("  tools={} (slim={})", specs.len(), srv.slim);
}

async fn run_smoke() -> Result<(), String> {
    let srv = McpServer {
        relay: relay_client::RelayClient::with_url("ws://127.0.0.1:1/server".to_string(), false),
        slim: false,
        compact: false,
    };
    let init = srv
        .handle(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" }
        }))
        .await
        .ok_or("missing initialize response")?;
    let list = srv
        .handle(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .await
        .ok_or("missing tools/list response")?;
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .ok_or("tools is not array")?
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    let guide = srv
        .handle(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "get_guide", "arguments": {} }
        }))
        .await
        .ok_or("missing get_guide response")?;
    if guide["result"]["isError"].as_bool() != Some(false) {
        return Err("get_guide returned isError=true".to_string());
    }
    println!("initialize: {init}");
    println!("tools ({}): {}", names.len(), names.join(" "));
    let first_line = guide["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .lines()
        .take(2)
        .collect::<Vec<_>>()
        .join("\n");
    println!("get_guide: {first_line}...");
    Ok(())
}

async fn run_stdio_server() {
    let srv = Arc::new(McpServer::from_env());
    let stdout = Arc::new(Mutex::new(tokio::io::stdout()));
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut tasks = JoinSet::new();

    log_stderr("info", "figma-bridge mcp server started");

    while let Ok(Some(line)) = lines.next_line().await {
        // Reap finished tasks continuously so long sessions do not leak JoinHandles.
        while tasks.try_join_next().is_some() {}

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(_) => {
                if !write_json_line(&stdout, &err_reply(Value::Null, -32700, "parse error")).await {
                    break;
                }
                continue;
            }
        };

        let srv_c = srv.clone();
        let out_c = stdout.clone();
        tasks.spawn(async move {
            if let Some(resp) = srv_c.handle(parsed).await {
                let _ = write_json_line(&out_c, &resp).await;
            }
        });
    }

    // Brief grace window to finish fast in-flight calls on stdin EOF without hanging 120s.
    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while tasks.join_next().await.is_some() {}
    })
    .await;
    tasks.abort_all();
}

async fn write_json_line(stdout: &Arc<Mutex<tokio::io::Stdout>>, value: &Value) -> bool {
    let Ok(mut raw) = serde_json::to_string(value) else {
        return true;
    };
    raw.push('\n');
    let mut out = stdout.lock().await;
    out.write_all(raw.as_bytes()).await.is_ok() && out.flush().await.is_ok()
}
