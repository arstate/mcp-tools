use crate::config::{agent_root, find_binary, App};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const CHILD_TIMEOUT_SECS: u64 = 60;

struct ChildSession {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Result<String, String>>,
    next_id: u64,
}

impl ChildSession {
    fn spawn(app: App) -> Result<Self, String> {
        let bin = find_binary(app.cli_name())
            .ok_or_else(|| format!("binary `{}` not found in ~/.local/bin or PATH", app.cli_name()))?;

        let root = agent_root(app);
        let root_str = root.to_string_lossy().to_string();

        let mut cmd = Command::new(&bin);
        cmd.arg("mcp");

        match app {
            App::Word | App::Deck | App::Pdf => {
                cmd.args([
                    "--automation-read-root",
                    &root_str,
                    "--automation-write-root",
                    &root_str,
                ]);
            }
            App::Grid => {}
        }

        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn {}: {e}", bin.display()))?;

        let stdin = child.stdin.take().ok_or("missing child stdin")?;
        let stdout = child.stdout.take().ok_or("missing child stdout")?;

        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => {
                        let _ = tx.send(Err("child MCP closed stdout unexpectedly".into()));
                        break;
                    }
                    Ok(_) => {
                        if tx.send(Ok(line.clone())).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(format!("child read failed: {e}")));
                        break;
                    }
                }
            }
        });

        let mut sess = Self {
            child,
            stdin,
            rx,
            next_id: 1,
        };

        let init_req = json!({
            "jsonrpc": "2.0",
            "id": sess.next_id,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "artcraft-office-mcp", "version": env!("CARGO_PKG_VERSION") }
            }
        });
        sess.next_id += 1;
        let init_resp = sess.send_raw(&init_req)?;
        if let Some(err) = init_resp.get("error") {
            let msg = err
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("initialize failed");
            return Err(format!("child initialize error: {msg}"));
        }

        let notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        let line = serde_json::to_string(&notif).map_err(|e| e.to_string())?;
        writeln!(sess.stdin, "{line}").map_err(|e| format!("child write failed: {e}"))?;
        sess.stdin.flush().map_err(|e| format!("child flush failed: {e}"))?;

        Ok(sess)
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn send_raw(&mut self, req: &Value) -> Result<Value, String> {
        let target_id = req.get("id").cloned();
        let line = serde_json::to_string(req).map_err(|e| e.to_string())?;
        writeln!(self.stdin, "{line}").map_err(|e| format!("child write failed: {e}"))?;
        self.stdin.flush().map_err(|e| format!("child flush failed: {e}"))?;

        let timeout = Duration::from_secs(CHILD_TIMEOUT_SECS);
        loop {
            match self.rx.recv_timeout(timeout) {
                Ok(Ok(raw_line)) => {
                    let trimmed = raw_line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let msg: Value = match serde_json::from_str(trimmed) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    if msg.get("id") == target_id.as_ref() {
                        return Ok(msg);
                    }
                }
                Ok(Err(e)) => return Err(format!("{e} (outcome unknown if mutation was sent)")),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    return Err(format!(
                        "child MCP timed out after {CHILD_TIMEOUT_SECS}s (outcome unknown if mutation was sent; inspect document before retrying)"
                    ));
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("child MCP channel disconnected (outcome unknown)".into());
                }
            }
        }
    }

    fn call_tool(&mut self, name: &str, args: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": args
            }
        });
        let resp = self.send_raw(&req)?;
        if let Some(err) = resp.get("error") {
            let msg = err
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("unknown JSON-RPC error");
            return Err(msg.to_string());
        }
        let result = resp.get("result").cloned().unwrap_or(Value::Null);
        let is_err = result.get("isError").and_then(|b| b.as_bool()).unwrap_or(false);
        if is_err {
            let text = extract_text(&result);
            return Err(text);
        }
        Ok(result)
    }
}

impl Drop for ChildSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Live GUI control channel for WordCraft (`wordcraft --control PORT --control-token-file PATH`).
/// Allows auto-launching the visible window and sending live engine/UI commands even when
/// `connectAgents` isn't toggled in GUI settings.
pub struct LiveWordSession {
    gui_child: Option<Child>,
    port: u16,
    token: String,
    token_file: PathBuf,
    next_id: u64,
}

impl LiveWordSession {
    pub fn ensure_running(&mut self) -> Result<(), String> {
        if let Some(ref mut ch) = self.gui_child {
            if matches!(ch.try_wait(), Ok(None)) && self.ping_control() {
                return Ok(());
            }
        }
        let gui_bin = find_binary(App::Word.gui_name())
            .ok_or_else(|| "wordcraft GUI binary not found in ~/.local/bin or PATH".to_string())?;

        let port = pick_free_port()?;
        let pid = std::process::id();
        let token_file = std::env::temp_dir().join(format!("wordcraft-live-{pid}-{port}.token"));
        let _ = fs::remove_file(&token_file);

        let mut cmd = Command::new(&gui_bin);
        cmd.args([
            "--control",
            &port.to_string(),
            "--control-token-file",
            &token_file.to_string_lossy(),
        ]);
        apply_display_env(&mut cmd);

        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to launch wordcraft GUI: {e}"))?;

        let deadline = Instant::now() + Duration::from_secs(15);
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        let mut token = String::new();
        while Instant::now() < deadline {
            if let Ok(raw) = fs::read_to_string(&token_file) {
                let t = raw.trim().to_string();
                if !t.is_empty() && TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
                    token = t;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(150));
        }

        if token.is_empty() {
            return Err("timed out waiting for WordCraft GUI control port (ensure display session is active)".into());
        }

        self.gui_child = Some(child);
        self.port = port;
        self.token = token;
        self.token_file = token_file;
        Ok(())
    }

    fn ping_control(&self) -> bool {
        if self.port == 0 {
            return false;
        }
        let addr: SocketAddr = ([127, 0, 0, 1], self.port).into();
        TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok()
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.ensure_running()?;
        let addr: SocketAddr = ([127, 0, 0, 1], self.port).into();
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
            .map_err(|e| format!("control connect failed: {e}"))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

        let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(stream);

        let auth_id = self.next_id;
        self.next_id += 1;
        let auth_req = json!({
            "id": auth_id,
            "method": "auth",
            "params": { "token": self.token }
        });
        writeln!(writer, "{auth_req}").map_err(|e| format!("auth write failed: {e}"))?;
        writer.flush().map_err(|e| format!("auth flush failed: {e}"))?;

        let mut line = String::new();
        reader.read_line(&mut line).map_err(|e| format!("auth read failed: {e}"))?;
        let auth_resp: Value = serde_json::from_str(line.trim())
            .map_err(|e| format!("invalid auth response: {e}"))?;
        if !auth_resp.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let err = auth_resp.get("error").and_then(|v| v.as_str()).unwrap_or("auth rejected");
            return Err(format!("control auth failed: {err}"));
        }

        let req_id = self.next_id;
        self.next_id += 1;
        let req = json!({
            "id": req_id,
            "method": method,
            "params": params
        });
        writeln!(writer, "{req}").map_err(|e| format!("control write failed: {e}"))?;
        writer.flush().map_err(|e| format!("control flush failed: {e}"))?;

        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| format!("control read failed: {e}"))?;
        if n == 0 {
            return Err("WordCraft control channel closed unexpectedly".into());
        }
        let resp: Value = serde_json::from_str(line.trim())
            .map_err(|e| format!("invalid control response: {e}"))?;
        if !resp.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let err = resp.get("error").and_then(|v| v.as_str()).unwrap_or("command failed");
            return Err(err.to_string());
        }
        Ok(resp.get("result").cloned().unwrap_or(Value::Null))
    }

    pub fn execute(&mut self, command: &str, params: Value, doc: Option<Value>) -> Result<Value, String> {
        let mut payload = json!({ "command": command, "params": params });
        if let Some(d) = doc {
            payload["doc"] = d;
        }
        self.call("engine.execute", payload)
    }

    pub fn type_live(&mut self, text: &str, paragraphs: bool, doc: Option<Value>) -> Result<(), String> {
        // Chunked typing so user can watch text appear live in the open WordCraft window.
        let chars: Vec<char> = text.chars().collect();
        let chunk_size = 18;
        let mut i = 0;
        while i < chars.len() {
            let end = (i + chunk_size).min(chars.len());
            let slice: String = chars[i..end].iter().collect();
            if paragraphs && slice.contains('\n') {
                let parts: Vec<&str> = slice.split('\n').collect();
                for (idx, part) in parts.iter().enumerate() {
                    if !part.is_empty() {
                        self.execute("text.insert", json!({ "text": part }), doc.clone())?;
                    }
                    if idx + 1 < parts.len() {
                        self.execute("text.newParagraph", json!({}), doc.clone())?;
                    }
                }
            } else {
                self.execute("text.insert", json!({ "text": slice }), doc.clone())?;
            }
            i = end;
            thread::sleep(Duration::from_millis(35));
        }
        Ok(())
    }
}

fn pick_free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind failed: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    Ok(port)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn apply_display_env(cmd: &mut Command) {
    let uid = unsafe_or_env_uid();
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("/run/user/{uid}"));
    cmd.env("XDG_RUNTIME_DIR", &runtime_dir);

    let wayland_sock = PathBuf::from(&runtime_dir).join("wayland-0");
    if std::env::var("WAYLAND_DISPLAY").ok().filter(|s| !s.is_empty()).is_none() && wayland_sock.exists() {
        cmd.env("WAYLAND_DISPLAY", "wayland-0");
        cmd.env("WORDCRAFT_WAYLAND", "1");
    } else if std::env::var("WAYLAND_DISPLAY").is_ok() && std::env::var("WORDCRAFT_WAYLAND").is_err() {
        cmd.env("WORDCRAFT_WAYLAND", "1");
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn apply_display_env(_cmd: &mut Command) {}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn unsafe_or_env_uid() -> String {
    if let Ok(u) = std::env::var("UID") {
        if !u.is_empty() {
            return u;
        }
    }
    if let Ok(out) = Command::new("id").arg("-u").output() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    "1000".to_string()
}

pub fn extract_text(result: &Value) -> String {
    if let Some(arr) = result.get("content").and_then(|c| c.as_array()) {
        let parts: Vec<&str> = arr
            .iter()
            .filter_map(|item| item.get("text").and_then(|t| t.as_str()))
            .collect();
        if !parts.is_empty() {
            return parts.join("\n");
        }
    }
    serde_json::to_string_pretty(result).unwrap_or_else(|_| result.to_string())
}

pub struct BridgePool {
    sessions: HashMap<App, ChildSession>,
    pub word_live: LiveWordSession,
}

impl BridgePool {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
            word_live: LiveWordSession {
                gui_child: None,
                port: 0,
                token: String::new(),
                token_file: PathBuf::new(),
                next_id: 1,
            },
        }
    }

    pub fn call_tool(&mut self, app: App, tool: &str, args: Value) -> Result<Value, String> {
        let need_spawn = match self.sessions.get_mut(&app) {
            Some(sess) => !sess.is_alive(),
            None => true,
        };
        if need_spawn {
            let sess = ChildSession::spawn(app)?;
            self.sessions.insert(app, sess);
        }
        let res = self
            .sessions
            .get_mut(&app)
            .ok_or_else(|| "session unavailable".to_string())?
            .call_tool(tool, args);
        if let Err(ref e) = res {
            if e.contains("timed out") || e.contains("closed stdout") || e.contains("disconnected") {
                self.sessions.remove(&app);
            }
        }
        res
    }
}
