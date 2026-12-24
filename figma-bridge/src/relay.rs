use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Mutex};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tokio_tungstenite::tungstenite::Message;

use crate::util::{now_ms, CALL_TIMEOUT_MS, MAX_WS_MESSAGE_BYTES, REPLACED_CODE};

const MAX_CLIENTS: usize = 32;
const MAX_PENDING_CALLS: usize = 128;
const OUTBOUND_QUEUE_CAP: usize = 64;
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Plugin,
    Server,
}

#[derive(Clone)]
struct TxHandle {
    conn_id: u64,
    tx: mpsc::Sender<Message>,
}

struct PendingCall {
    client_conn_id: u64,
    client_tx: mpsc::Sender<Message>,
    cid: Value,
    timeout_handle: tokio::task::JoinHandle<()>,
}

#[derive(Clone)]
struct SelectionSnapshot {
    nodes: Value,
    count: Value,
    at: u64,
}

struct RelayState {
    next_conn_id: u64,
    next_call_id: u64,
    plugin: Option<TxHandle>,
    clients: HashMap<u64, mpsc::Sender<Message>>,
    pending: HashMap<u64, PendingCall>,
    last_selection: Option<SelectionSnapshot>,
}

impl RelayState {
    fn new() -> Self {
        Self {
            next_conn_id: 1,
            next_call_id: 1,
            plugin: None,
            clients: HashMap::new(),
            pending: HashMap::new(),
            last_selection: None,
        }
    }

    fn reject_all_pending(&mut self, err_msg: &str) {
        let entries: Vec<(u64, PendingCall)> = self.pending.drain().collect();
        for (_, p) in entries {
            p.timeout_handle.abort();
            let payload = json!({
                "cid": p.cid,
                "ok": false,
                "error": err_msg,
            });
            let text = Message::Text(payload.to_string());
            if let Err(tokio::sync::mpsc::error::TrySendError::Full(msg)) =
                p.client_tx.try_send(text)
            {
                let tx = p.client_tx.clone();
                tokio::spawn(async move {
                    let _ = tokio::time::timeout(Duration::from_secs(2), tx.send(msg)).await;
                });
            }
        }
    }

    fn cancel_client_pending(&mut self, client_conn_id: u64) {
        let to_remove: Vec<u64> = self
            .pending
            .iter()
            .filter(|(_, p)| p.client_conn_id == client_conn_id)
            .map(|(&k, _)| k)
            .collect();
        for k in to_remove {
            if let Some(p) = self.pending.remove(&k) {
                p.timeout_handle.abort();
            }
        }
    }
}

pub async fn run_relay_daemon(addr: &str) -> Result<(), String> {
    if let Ok(parsed) = addr.parse::<SocketAddr>() {
        if !parsed.ip().is_loopback() {
            eprintln!(
                "[relay] WARNING: binding to non-loopback address {addr} exposes Figma control without auth"
            );
        }
    }
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("failed to bind relay on {addr}: {e}"))?;
    eprintln!("[relay] listening on ws://{addr}");

    // ponytail: also bind [::1]:<port> when running on 127.0.0.1 so `localhost` works on IPv6-first systems;
    // remove best-effort path only if dual-stack listener replaces it.
    let v6_listener = match addr.parse::<SocketAddr>() {
        Ok(SocketAddr::V4(v4)) if v4.ip().is_loopback() => {
            let v6_addr = SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], v4.port()));
            match TcpListener::bind(v6_addr).await {
                Ok(l) => {
                    eprintln!("[relay] listening on ws://{v6_addr}");
                    Some(l)
                }
                Err(e) => {
                    eprintln!(
                        "[relay] WARNING: could not bind IPv6 loopback {v6_addr}: {e} (IPv6-first localhost may hit another listener)"
                    );
                    None
                }
            }
        }
        _ => None,
    };

    if let Some(l6) = v6_listener {
        serve_listeners(vec![listener, l6]).await
    } else {
        serve_listener(listener).await
    }
}

pub async fn serve_listener(listener: TcpListener) -> Result<(), String> {
    serve_listeners(vec![listener]).await
}

async fn serve_listeners(listeners: Vec<TcpListener>) -> Result<(), String> {
    let state = Arc::new(Mutex::new(RelayState::new()));
    let mut set = tokio::task::JoinSet::new();

    for listener in listeners {
        let state_clone = state.clone();
        set.spawn(async move {
            loop {
                let (stream, peer) = match listener.accept().await {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("[relay] accept error: {e}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let st = state_clone.clone();
                tokio::spawn(async move {
                    handle_conn(stream, peer, st).await;
                });
            }
        });
    }

    while set.join_next().await.is_some() {}
    Ok(())
}

fn ws_config() -> WebSocketConfig {
    WebSocketConfig {
        max_message_size: Some(MAX_WS_MESSAGE_BYTES),
        max_frame_size: Some(MAX_WS_MESSAGE_BYTES),
        ..Default::default()
    }
}

fn is_forbidden_origin(role: Role, origin: &str) -> bool {
    match role {
        // Native MCP CLI clients never send Origin. Reject ANY Origin (including `null`, `file://`, `http(s)://`).
        Role::Server => true,
        // Sandboxed Figma Desktop plugin iframe sends `Origin: null` (or no Origin).
        // Reject any web/extension origin so browser tabs cannot hijack `/plugin`.
        Role::Plugin => !origin.eq_ignore_ascii_case("null"),
    }
}

async fn send_reliable(tx: &mpsc::Sender<Message>, msg: Message) {
    if let Err(tokio::sync::mpsc::error::TrySendError::Full(m)) = tx.try_send(msg) {
        let _ = tokio::time::timeout(Duration::from_secs(2), tx.send(m)).await;
    }
}

async fn handle_conn(stream: TcpStream, _peer: SocketAddr, state: Arc<Mutex<RelayState>>) {
    let role_cell = Arc::new(StdMutex::new(None::<Role>));
    let role_cb = role_cell.clone();

    let ws_stream = match tokio_tungstenite::accept_hdr_async_with_config(
        stream,
        move |req: &Request, resp: Response| -> Result<Response, ErrorResponse> {
            let path = req.uri().path();
            let role = match path {
                "/plugin" => Role::Plugin,
                "/server" => Role::Server,
                _ => {
                    let mut r = ErrorResponse::new(Some("figma-bridge relay\n".to_string()));
                    *r.status_mut() = StatusCode::OK;
                    return Err(r);
                }
            };
            if let Some(origin) = req.headers().get("origin").and_then(|v| v.to_str().ok()) {
                if is_forbidden_origin(role, origin.trim()) {
                    let mut r = ErrorResponse::new(Some("forbidden origin".to_string()));
                    *r.status_mut() = StatusCode::FORBIDDEN;
                    return Err(r);
                }
            }
            if let Ok(mut guard) = role_cb.lock() {
                *guard = Some(role);
            }
            Ok(resp)
        },
        Some(ws_config()),
    )
    .await
    {
        Ok(ws) => ws,
        Err(_) => return,
    };

    let role = match role_cell.lock().ok().and_then(|g| *g) {
        Some(r) => r,
        None => return,
    };

    let (mut ws_write, mut ws_read) = ws_stream.split();
    let (tx, mut rx) = mpsc::channel::<Message>(OUTBOUND_QUEUE_CAP);

    let writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let is_close = matches!(msg, Message::Close(_));
            if ws_write.send(msg).await.is_err() {
                break;
            }
            if is_close {
                break;
            }
        }
    });

    let conn_id = {
        let mut st = state.lock().await;
        if role == Role::Server && st.clients.len() >= MAX_CLIENTS {
            drop(st);
            let _ = tx.try_send(Message::Close(Some(CloseFrame {
                code: CloseCode::Policy,
                reason: "too many server clients".into(),
            })));
            drop(tx);
            let _ = tokio::time::timeout(Duration::from_millis(250), writer).await;
            return;
        }
        let id = st.next_conn_id;
        st.next_conn_id = st.next_conn_id.wrapping_add(1);
        match role {
            Role::Plugin => {
                if let Some(old) = st.plugin.take() {
                    st.reject_all_pending("Figma plugin replaced by a newer window. Retry.");
                    let close = Message::Close(Some(CloseFrame {
                        code: CloseCode::Library(REPLACED_CODE),
                        reason: "replaced by a newer plugin window".into(),
                    }));
                    if let Err(tokio::sync::mpsc::error::TrySendError::Full(msg)) =
                        old.tx.try_send(close)
                    {
                        let old_tx = old.tx.clone();
                        tokio::spawn(async move {
                            let _ =
                                tokio::time::timeout(Duration::from_secs(2), old_tx.send(msg))
                                    .await;
                        });
                    }
                }
                st.plugin = Some(TxHandle {
                    conn_id: id,
                    tx: tx.clone(),
                });
                eprintln!("[relay] plugin connected (conn={id})");
            }
            Role::Server => {
                st.clients.insert(id, tx.clone());
                if let Some(sel) = st.last_selection.clone() {
                    let replay = json!({
                        "event": "selectionchange",
                        "nodes": sel.nodes,
                        "count": sel.count,
                        "at": sel.at,
                    });
                    let _ = tx.try_send(Message::Text(replay.to_string()));
                }
                eprintln!("[relay] server connected (conn={id})");
            }
        }
        id
    };

    let mut heartbeat = tokio::time::interval(HEARTBEAT_INTERVAL);
    heartbeat.tick().await;
    let mut last_activity = tokio::time::Instant::now();

    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if last_activity.elapsed() >= IDLE_TIMEOUT {
                    break;
                }
                if tx.try_send(Message::Ping(Vec::new())).is_err() {
                    break;
                }
            }
            maybe_frame = ws_read.next() => {
                let Some(frame) = maybe_frame else { break; };
                last_activity = tokio::time::Instant::now();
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

                match role {
                    Role::Plugin => handle_plugin_msg(&state, conn_id, &tx, msg).await,
                    Role::Server => handle_server_msg(&state, conn_id, &tx, msg).await,
                }
            }
        }
    }

    {
        let mut st = state.lock().await;
        match role {
            Role::Plugin => {
                if st.plugin.as_ref().map(|p| p.conn_id) == Some(conn_id) {
                    st.plugin = None;
                    st.last_selection = None;
                    st.reject_all_pending(
                        "Figma disconnected mid-call. Re-run the plugin and retry.",
                    );
                }
                eprintln!("[relay] plugin disconnected (conn={conn_id})");
            }
            Role::Server => {
                st.clients.remove(&conn_id);
                st.cancel_client_pending(conn_id);
                eprintln!("[relay] server disconnected (conn={conn_id})");
            }
        }
    }

    drop(tx);
    let _ = tokio::time::timeout(Duration::from_millis(250), writer).await;
}

async fn handle_plugin_msg(
    state: &Arc<Mutex<RelayState>>,
    conn_id: u64,
    tx: &mpsc::Sender<Message>,
    msg: Value,
) {
    if msg.get("type").and_then(Value::as_str) == Some("ping") {
        let st = state.lock().await;
        if st.plugin.as_ref().map(|p| p.conn_id) != Some(conn_id) {
            return;
        }
        let _ = tx.try_send(Message::Text(json!({ "type": "pong" }).to_string()));
        return;
    }

    if msg.get("type").and_then(Value::as_str) == Some("event") {
        if msg.get("name").and_then(Value::as_str) == Some("selectionchange") {
            let nodes = msg
                .get("nodes")
                .filter(|v| v.is_array())
                .cloned()
                .unwrap_or_else(|| json!([]));
            let node_len = nodes.as_array().map(|a| a.len()).unwrap_or(0);
            let count = msg
                .get("count")
                .and_then(Value::as_u64)
                .map(|n| json!(n.min(node_len as u64)))
                .unwrap_or_else(|| json!(node_len));
            let at = now_ms();
            let payload = Message::Text(
                json!({
                    "event": "selectionchange",
                    "nodes": nodes.clone(),
                    "count": count.clone(),
                    "at": at,
                })
                .to_string(),
            );
            let mut st = state.lock().await;
            if st.plugin.as_ref().map(|p| p.conn_id) != Some(conn_id) {
                return;
            }
            st.last_selection = Some(SelectionSnapshot { nodes, count, at });
            let mut dead = Vec::new();
            for (&cid, client_tx) in &st.clients {
                if client_tx.try_send(payload.clone()).is_err() {
                    dead.push(cid);
                }
            }
            for cid in dead {
                st.clients.remove(&cid);
                st.cancel_client_pending(cid);
            }
        }
        return;
    }

    let call_id = match msg.get("id").and_then(Value::as_u64) {
        Some(id) => id,
        None => return,
    };

    let entry = {
        let mut st = state.lock().await;
        if st.plugin.as_ref().map(|p| p.conn_id) != Some(conn_id) {
            return;
        }
        st.pending.remove(&call_id)
    };
    if let Some(p) = entry {
        p.timeout_handle.abort();
        let ok = msg.get("ok").and_then(Value::as_bool).unwrap_or(false);
        let reply = if ok {
            json!({
                "cid": p.cid,
                "ok": true,
                "result": msg.get("result").cloned().unwrap_or(Value::Null),
            })
        } else {
            let err = msg
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("unknown plugin error");
            json!({
                "cid": p.cid,
                "ok": false,
                "error": err,
            })
        };
        send_reliable(&p.client_tx, Message::Text(reply.to_string())).await;
    }
}

async fn handle_server_msg(
    state: &Arc<Mutex<RelayState>>,
    client_conn_id: u64,
    client_tx: &mpsc::Sender<Message>,
    msg: Value,
) {
    let cid = match msg.get("cid") {
        Some(v) if v.is_number() => v.clone(),
        _ => return,
    };
    let method = match msg.get("method").and_then(Value::as_str) {
        Some(m) => m.to_string(),
        None => return,
    };
    let params = msg.get("params").cloned().unwrap_or(Value::Null);

    // Hold lock across send + pending insert so fast plugin responses or disconnects cannot race.
    let mut st = state.lock().await;
    if st.pending.len() >= MAX_PENDING_CALLS {
        let err = json!({
            "cid": cid,
            "ok": false,
            "error": format!("Too many concurrent calls in flight (max {MAX_PENDING_CALLS})."),
        });
        let _ = client_tx.try_send(Message::Text(err.to_string()));
        return;
    }

    let plugin_handle = match st.plugin.clone() {
        Some(p) => p,
        None => {
            let err = json!({
                "cid": cid,
                "ok": false,
                "error": "Figma is not connected. Open the Figma desktop app, open the file, then run the figma-bridge plugin from Plugins > Development.",
            });
            let _ = client_tx.try_send(Message::Text(err.to_string()));
            return;
        }
    };

    let call_id = st.next_call_id;
    st.next_call_id = st.next_call_id.wrapping_add(1);

    let forward = json!({
        "id": call_id,
        "method": method,
        "params": params,
    });

    if plugin_handle.tx.try_send(Message::Text(forward.to_string())).is_err() {
        let err = json!({
            "cid": cid,
            "ok": false,
            "error": "Failed to forward call to Figma plugin. Re-run the plugin and retry.",
        });
        let _ = client_tx.try_send(Message::Text(err.to_string()));
        return;
    }

    let state_timeout = state.clone();
    let method_name = method;
    let timeout_handle = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(CALL_TIMEOUT_MS)).await;
        let entry = {
            let mut st = state_timeout.lock().await;
            st.pending.remove(&call_id)
        };
        if let Some(p) = entry {
            let err = json!({
                "cid": p.cid,
                "ok": false,
                "error": format!("Figma call {method_name} timed out after {}s", CALL_TIMEOUT_MS / 1000),
            });
            send_reliable(&p.client_tx, Message::Text(err.to_string())).await;
        }
    });

    st.pending.insert(
        call_id,
        PendingCall {
            client_conn_id,
            client_tx: client_tx.clone(),
            cid,
            timeout_handle,
        },
    );
}
