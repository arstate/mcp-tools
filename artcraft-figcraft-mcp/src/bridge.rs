use crate::config::{agent_root, find_binary, CLI_NAME};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const CHILD_TIMEOUT_SECS: u64 = 60;

pub struct ChildSession {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Result<String, String>>,
    next_id: u64,
    headless: bool,
}

impl ChildSession {
    fn spawn(headless: bool) -> Result<Self, String> {
        let bin = find_binary(CLI_NAME)
            .ok_or_else(|| format!("binary `{CLI_NAME}` not found in ~/.local/bin or PATH"))?;

        let root = agent_root();
        let root_str = root.to_string_lossy().to_string();

        let mut cmd = Command::new(&bin);
        cmd.arg("mcp");
        if headless {
            cmd.arg("--headless");
        } else {
            cmd.args(["--when-closed", "headless"]);
        }
        cmd.args([
            "--automation-read-root",
            &root_str,
            "--automation-write-root",
            &root_str,
        ]);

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
                        let _ = tx.send(Err("figcraft-cli MCP closed stdout unexpectedly".into()));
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
            headless,
        };

        let init_req = json!({
            "jsonrpc": "2.0",
            "id": sess.next_id,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "artcraft-figcraft-mcp", "version": env!("CARGO_PKG_VERSION") }
            }
        });
        sess.next_id += 1;
        let init_resp = sess.send_raw(&init_req)?;
        if let Some(err) = init_resp.get("error") {
            let msg = err
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("initialize failed");
            return Err(format!("figcraft-cli initialize error: {msg}"));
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
                        "figcraft-cli MCP timed out after {CHILD_TIMEOUT_SECS}s (outcome unknown)"
                    ));
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("figcraft-cli MCP channel disconnected".into());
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
            return Err(extract_text(&result));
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

pub struct FigBridge {
    session: Option<ChildSession>,
}

impl FigBridge {
    pub fn new() -> Self {
        Self { session: None }
    }

    pub fn call_tool(&mut self, tool: &str, args: Value, headless: bool) -> Result<Value, String> {
        let need_spawn = match self.session {
            Some(ref mut s) => !s.is_alive() || s.headless != headless,
            None => true,
        };
        if need_spawn {
            self.session = Some(ChildSession::spawn(headless)?);
        }
        let res = self
            .session
            .as_mut()
            .ok_or_else(|| "session unavailable".to_string())?
            .call_tool(tool, args);
        if let Err(ref e) = res {
            if e.contains("timed out") || e.contains("closed stdout") || e.contains("disconnected") {
                self.session = None;
            }
        }
        res
    }
}
