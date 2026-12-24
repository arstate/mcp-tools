mod bridge;
mod config;
mod focus;
mod router;

use bridge::BridgePool;
use config::{agent_root, find_binary, App};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-check") {
        run_self_check();
        return;
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("artcraft-office-mcp {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut pool = BridgePool::new();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(_) => break,
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let _ = writeln!(out, "{err_resp}");
                let _ = out.flush();
                continue;
            }
        };

        if let Some(resp) = handle_request(&mut pool, req) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}

fn handle_request(pool: &mut BridgePool, req: Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    if id.is_none() || method.starts_with("notifications/") {
        return None;
    }
    let id = id.unwrap_or(Value::Null);

    match method {
        "initialize" => {
            let proto = params
                .get("protocolVersion")
                .and_then(|p| p.as_str())
                .unwrap_or("2024-11-05");
            Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": proto,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "artcraft-office-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }))
        }
        "ping" => Some(json!({ "jsonrpc": "2.0", "id": id, "result": {} })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": router::tool_definitions() }
        })),
        "tools/call" => {
            let name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match router::dispatch(pool, name, args) {
                Ok(res) => Some(json!({ "jsonrpc": "2.0", "id": id, "result": res })),
                Err(msg) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": msg }],
                        "isError": true
                    }
                })),
            }
        }
        "resources/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "resources": [] }
        })),
        "prompts/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "prompts": [] }
        })),
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        })),
    }
}

fn run_self_check() {
    println!("artcraft-office-mcp v{}", env!("CARGO_PKG_VERSION"));
    for app in App::all() {
        let cli = find_binary(app.cli_name())
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "MISSING".into());
        let gui = find_binary(app.gui_name())
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "MISSING".into());
        let root = agent_root(app);
        println!("  {:<10} cli={} gui={} root={}", app.display_name(), cli, gui, root.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_list_has_24_tools() {
        let tools = router::tool_definitions();
        let arr = tools.as_array().expect("tools array");
        assert_eq!(arr.len(), 24);
    }

    #[test]
    fn unknown_tool_returns_is_error() {
        let mut pool = BridgePool::new();
        let req = json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": { "name": "nonexistent_tool", "arguments": {} }
        });
        let resp = handle_request(&mut pool, req).expect("response");
        assert_eq!(resp["result"]["isError"], Value::Bool(true));
    }

    #[test]
    fn word_edit_requires_at_least_one_field() {
        let mut pool = BridgePool::new();
        let err = router::dispatch(&mut pool, "word_edit", json!({})).unwrap_err();
        assert!(err.contains("requires at least one"));
    }

    #[test]
    fn office_status_succeeds() {
        let mut pool = BridgePool::new();
        let res = router::dispatch(&mut pool, "office_status", json!({})).expect("status ok");
        let txt = res["content"][0]["text"].as_str().unwrap();
        assert!(txt.contains("WordCraft"));
        assert!(txt.contains("GridCraft"));
        assert!(txt.contains("DeckCraft"));
        assert!(txt.contains("PdfCraft"));
    }
}
