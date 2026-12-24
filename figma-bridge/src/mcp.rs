use serde_json::{json, Value};

use crate::relay_client::RelayClient;
use crate::tools::{mutate, pages, read, text_content};
use crate::util::{log_stderr, now_ms};

pub const SERVER_NAME: &str = "figma-bridge";
pub const SERVER_VERSION: &str = "0.4.0-rs";
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

const SLIM_TOOL_NAMES: &[&str] = &[
    "get_basic_info",
    "get_selection",
    "get_tree_summary",
    "get_node",
    "get_layout",
    "find_nodes",
    "get_screenshot",
    "export_node",
    "create_svg",
    "update_text",
    "execute",
];

#[derive(Clone)]
pub struct McpServer {
    pub relay: RelayClient,
    pub slim: bool,
    pub compact: bool,
}

impl McpServer {
    pub fn from_env() -> Self {
        let slim = std::env::var("FIGMA_BRIDGE_SLIM").ok().as_deref() == Some("1");
        let compact =
            slim || std::env::var("FIGMA_BRIDGE_COMPACT").ok().as_deref() == Some("1");
        Self {
            relay: RelayClient::new(),
            slim,
            compact,
        }
    }

    pub fn tool_specs(&self) -> Vec<Value> {
        let mut all = Vec::new();
        all.extend(read::specs());
        all.extend(mutate::specs());
        all.extend(pages::specs());
        if self.slim {
            all.retain(|t| {
                t.get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|n| SLIM_TOOL_NAMES.contains(&n))
            });
        }
        all
    }

    pub async fn handle(&self, raw: Value) -> Option<Value> {
        let obj = match raw.as_object() {
            Some(m) => m,
            None => return Some(err_reply(Value::Null, -32600, "invalid request")),
        };

        let raw_id = obj.get("id").filter(|v| {
            v.is_string() || v.is_number() || v.is_null()
        });
        let has_id = obj.contains_key("id");
        let id = raw_id.cloned().unwrap_or(Value::Null);

        if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Some(err_reply(id, -32600, "invalid request"));
        }
        let method = match obj.get("method").and_then(Value::as_str) {
            Some(m) => m,
            None => return Some(err_reply(id, -32600, "invalid request")),
        };
        if has_id && raw_id.is_none() {
            return Some(err_reply(Value::Null, -32600, "invalid request"));
        }

        let params = match obj.get("params") {
            None | Some(Value::Null) => json!({}),
            Some(p) if p.is_object() => p.clone(),
            Some(_) => return Some(err_reply(id, -32602, "params must be an object")),
        };

        match method {
            "initialize" => {
                let requested = params.get("protocolVersion").and_then(Value::as_str);
                let pv = requested
                    .filter(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(v))
                    .unwrap_or(SUPPORTED_PROTOCOL_VERSIONS[0]);
                Some(reply(
                    id,
                    json!({
                        "protocolVersion": pv,
                        "capabilities": { "tools": {} },
                        "serverInfo": {
                            "name": SERVER_NAME,
                            "version": SERVER_VERSION,
                        }
                    }),
                ))
            }
            "notifications/initialized" if !has_id => None,
            "ping" => Some(reply(id, json!({}))),
            "tools/list" => Some(reply(id, json!({ "tools": self.tool_specs() }))),
            "tools/call" => {
                if !has_id {
                    return None;
                }
                Some(self.tools_call(id, &params).await)
            }
            _ if method.starts_with("notifications/") && !has_id => None,
            _ => Some(err_reply(id, -32601, &format!("method not found: {method}"))),
        }
    }

    async fn tools_call(&self, id: Value, params: &Value) -> Value {
        let name = match params.get("name").and_then(Value::as_str) {
            Some(n) => n,
            None => return err_reply(id, -32602, "tools/call requires name"),
        };
        let args = match params.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(v) if v.is_object() => v.clone(),
            Some(_) => return err_reply(id, -32602, "tools/call arguments must be an object"),
        };

        let started = now_ms();
        let outcome = if let Some(r) = read::run(name, &args, &self.relay, self.compact).await {
            r
        } else if let Some(r) = mutate::run(name, &args, &self.relay, self.compact).await {
            r
        } else if let Some(r) = pages::run(name, &args, &self.relay, self.compact).await {
            r
        } else {
            return err_reply(id, -32602, &format!("unknown tool: {name}"));
        };

        let elapsed = now_ms().saturating_sub(started);
        match outcome {
            Ok(content) => {
                log_stderr("info", &format!("tool ok name={name} ms={elapsed}"));
                reply(id, json!({ "content": content, "isError": false }))
            }
            Err(err) => {
                log_stderr(
                    "error",
                    &format!("tool failed name={name} ms={elapsed} err={err}"),
                );
                reply(
                    id,
                    json!({ "content": text_content(&format!("Error: {err}")), "isError": true }),
                )
            }
        }
    }
}

pub fn reply(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

pub fn err_reply(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message,
        }
    })
}
