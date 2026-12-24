use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::sync::{mpsc, oneshot, Mutex};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

use crate::util::{now_ms, CALL_TIMEOUT_MS, MAX_WS_MESSAGE_BYTES, RELAY_URL};

const CLIENT_QUEUE_CAP: usize = 64;

pub fn default_relay_log_path() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return Some(std::path::PathBuf::from(home).join("Library/Logs/figma-bridge-relay.log"));
    }
    #[cfg(target_os = "windows")]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return Some(
            std::path::PathBuf::from(local)
                .join("figma-bridge")
                .join("relay.log"),
        );
    }
    if let Some(state) = std::env::var_os("XDG_STATE_HOME") {
        return Some(std::path::PathBuf::from(state).join("figma-bridge-relay.log"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        return Some(std::path::PathBuf::from(home).join(".local/state/figma-bridge-relay.log"));
    }
    None
}

#[derive(Clone)]
pub struct SelectionCache {
    pub nodes: Value,
    pub count: usize,
    pub at: u64,
}

struct ClientInner {
    url: String,
    tx: Option<mpsc::Sender<Message>>,
    conn_id: u64,
    next_cid: u64,
    pending: HashMap<u64, oneshot::Sender<Result<Value, String>>>,
    last_selection: Option<SelectionCache>,
    reader_task: Option<tokio::task::JoinHandle<()>>,
    writer_task: Option<tokio::task::JoinHandle<()>>,
}

impl ClientInner {
    fn reject_all(&mut self, err: &str) {
        for (_, waiter) in self.pending.drain() {
            let _ = waiter.send(Err(err.to_string()));
        }
    }
}

#[derive(Clone)]
pub struct RelayClient {
    inner: Arc<Mutex<ClientInner>>,
    connect_lock: Arc<Mutex<()>>,
    auto_spawn: bool,
}

impl RelayClient {
    pub fn new() -> Self {
        Self::with_url(RELAY_URL.to_string(), true)
    }

    pub fn with_url(url: String, auto_spawn: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(ClientInner {
                url,
                tx: None,
                conn_id: 0,
                next_cid: 1,
                pending: HashMap::new(),
                last_selection: None,
                reader_task: None,
                writer_task: None,
            })),
            connect_lock: Arc::new(Mutex::new(())),
            auto_spawn,
        }
    }

    pub async fn selection_cache(&self) -> Option<SelectionCache> {
        self.inner.lock().await.last_selection.clone()
    }

    fn open_relay_log() -> (Stdio, Stdio) {
        let Some(log_path) = std::env::var_os("FIGMA_BRIDGE_RELAY_LOG")
            .map(std::path::PathBuf::from)
            .or_else(default_relay_log_path)
        else {
            return (Stdio::null(), Stdio::null());
        };
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut opts = std::fs::OpenOptions::new();
        opts.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&log_path) {
            Ok(file) => {
                let err_file = file
                    .try_clone()
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null());
                (Stdio::from(file), err_file)
            }
            Err(_) => (Stdio::null(), Stdio::null()),
        }
    }

    fn spawn_relay_daemon() {
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return,
        };
        let (stdout, stderr) = Self::open_relay_log();

        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--relay")
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr);

        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW (do NOT combine with DETACHED_PROCESS).
            cmd.creation_flags(0x0000_0200 | 0x0800_0000);
        }
        let _ = cmd.spawn();
    }

    async fn try_connect_once(&self) -> Result<(), String> {
        let url = { self.inner.lock().await.url.clone() };
        let cfg = WebSocketConfig {
            max_message_size: Some(MAX_WS_MESSAGE_BYTES),
            max_frame_size: Some(MAX_WS_MESSAGE_BYTES),
            ..Default::default()
        };

        let connect_fut = tokio_tungstenite::connect_async_with_config(&url, Some(cfg), false);
        let (ws_stream, _) = tokio::time::timeout(Duration::from_millis(2000), connect_fut)
            .await
            .map_err(|_| "relay connect timed out".to_string())?
            .map_err(|e| format!("relay connect failed: {e}"))?;

        let (mut ws_write, mut ws_read) = ws_stream.split();
        let (tx, mut rx) = mpsc::channel::<Message>(CLIENT_QUEUE_CAP);

        let writer_task = tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                if ws_write.send(msg).await.is_err() {
                    break;
                }
            }
        });

        let inner_ref = self.inner.clone();
        let conn_id = {
            let mut inner = self.inner.lock().await;
            inner.conn_id = inner.conn_id.wrapping_add(1);
            let cid = inner.conn_id;
            if let Some(old_r) = inner.reader_task.take() {
                old_r.abort();
            }
            if let Some(old_w) = inner.writer_task.take() {
                old_w.abort();
            }
            if !inner.pending.is_empty() {
                inner.reject_all("Relay reconnected. Retry in-flight call.");
            }
            inner.tx = Some(tx);
            inner.writer_task = Some(writer_task);
            cid
        };

        let reader_task = tokio::spawn(async move {
            while let Some(frame) = ws_read.next().await {
                let raw_text = match frame {
                    Ok(Message::Text(t)) => t,
                    Ok(Message::Binary(b)) => match String::from_utf8(b) {
                        Ok(t) => t,
                        Err(_) => continue,
                    },
                    Ok(Message::Ping(_)) | Ok(Message::Pong(_)) | Ok(Message::Frame(_)) => continue,
                    Ok(Message::Close(_)) | Err(_) => break,
                };
                let msg: Value = match serde_json::from_str::<Value>(&raw_text) {
                    Ok(v) if v.is_object() => v,
                    _ => continue,
                };
                if msg.get("event").and_then(Value::as_str) == Some("selectionchange") {
                    let nodes = msg
                        .get("nodes")
                        .filter(|v| v.is_array())
                        .cloned()
                        .unwrap_or_else(|| json!([]));
                    let fallback_len = nodes.as_array().map(|a| a.len()).unwrap_or(0);
                    let count = msg
                        .get("count")
                        .and_then(Value::as_u64)
                        .and_then(|n| usize::try_from(n).ok())
                        .unwrap_or(fallback_len);
                    let at = msg
                        .get("at")
                        .and_then(Value::as_u64)
                        .unwrap_or_else(now_ms);
                    let mut inner = inner_ref.lock().await;
                    if inner.conn_id == conn_id {
                        inner.last_selection = Some(SelectionCache { nodes, count, at });
                    }
                    continue;
                }
                if let Some(cid) = msg.get("cid").and_then(Value::as_u64) {
                    let waiter = {
                        let mut inner = inner_ref.lock().await;
                        if inner.conn_id == conn_id {
                            inner.pending.remove(&cid)
                        } else {
                            None
                        }
                    };
                    if let Some(w) = waiter {
                        let ok = msg.get("ok").and_then(Value::as_bool).unwrap_or(false);
                        if ok {
                            let _ = w.send(Ok(msg.get("result").cloned().unwrap_or(Value::Null)));
                        } else {
                            let err = msg
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown plugin error");
                            let _ = w.send(Err(err.to_string()));
                        }
                    }
                }
            }
            let mut inner = inner_ref.lock().await;
            if inner.conn_id == conn_id {
                inner.tx = None;
                inner.reject_all("Relay connection lost. Re-run the plugin and retry.");
            }
        });

        let mut inner = self.inner.lock().await;
        if inner.conn_id == conn_id {
            inner.reader_task = Some(reader_task);
        } else {
            reader_task.abort();
        }
        Ok(())
    }

    pub async fn ensure_relay(&self) -> Result<(), String> {
        {
            let inner = self.inner.lock().await;
            if inner.tx.as_ref().is_some_and(|t| !t.is_closed()) {
                return Ok(());
            }
        }
        let _guard = self.connect_lock.lock().await;
        {
            let inner = self.inner.lock().await;
            if inner.tx.as_ref().is_some_and(|t| !t.is_closed()) {
                return Ok(());
            }
        }
        if self.try_connect_once().await.is_ok() {
            return Ok(());
        }
        if !self.auto_spawn {
            return Err("Could not connect to figma-bridge relay".to_string());
        }
        Self::spawn_relay_daemon();
        for _ in 0..15 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if self.try_connect_once().await.is_ok() {
                return Ok(());
            }
        }
        Err(format!(
            "Could not start the figma-bridge relay at {}. Start it manually: figma-bridge-mcp --relay",
            self.inner.lock().await.url
        ))
    }

    pub async fn call_plugin(&self, method: &str, params: Value) -> Result<Value, String> {
        self.ensure_relay().await?;
        let (cid, rx) = {
            let mut inner = self.inner.lock().await;
            let tx = inner
                .tx
                .clone()
                .ok_or_else(|| "Relay socket is not open. Retry.".to_string())?;
            let cid = inner.next_cid;
            inner.next_cid = inner.next_cid.wrapping_add(1);
            let (otx, orx) = oneshot::channel();
            inner.pending.insert(cid, otx);
            let payload = json!({
                "cid": cid,
                "method": method,
                "params": params,
            });
            match tx.try_send(Message::Text(payload.to_string())) {
                Ok(()) => {}
                Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => {
                    inner.pending.remove(&cid);
                    return Err("Relay outbound queue full. Retry.".to_string());
                }
                Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {
                    inner.pending.remove(&cid);
                    inner.tx = None;
                    return Err("Relay connection closed while sending. Retry.".to_string());
                }
            }
            (cid, orx)
        };

        match tokio::time::timeout(Duration::from_millis(CALL_TIMEOUT_MS), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err("Relay connection dropped during call.".to_string()),
            Err(_) => {
                let mut inner = self.inner.lock().await;
                inner.pending.remove(&cid);
                Err(format!(
                    "Figma call {method} timed out after {}s",
                    CALL_TIMEOUT_MS / 1000
                ))
            }
        }
    }

    pub async fn exec(&self, code: &str) -> Result<Value, String> {
        self.call_plugin("execute", json!({ "code": code })).await
    }
}
