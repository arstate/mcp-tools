/**
 * figma-bridge plugin UI iframe.
 *
 * Owns the WebSocket (the main plugin sandbox has none) and shuttles
 * requests to the Plugin API sandbox over postMessage. Reconnects with
 * exponential backoff, capped at 10s.
 */

const RELAY_URL = "ws://localhost:4395/plugin";
const MAX_BACKOFF_MS = 10_000;
const REPLACED_CODE = 4001;
const HEARTBEAT_MS = 20_000;
const PONG_TIMEOUT_MS = 10_000;

let ws: WebSocket | null = null;
let backoff = 500;
let heartbeatTimer: ReturnType<typeof setInterval> | null = null;
let pongTimer: ReturnType<typeof setTimeout> | null = null;
let reconnectTimer: ReturnType<typeof setTimeout> | null = null;

function clearReconnect() {
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
}

function stopHeartbeat() {
  if (heartbeatTimer) {
    clearInterval(heartbeatTimer);
    heartbeatTimer = null;
  }
  if (pongTimer) {
    clearTimeout(pongTimer);
    pongTimer = null;
  }
}

function startHeartbeat() {
  stopHeartbeat();
  heartbeatTimer = setInterval(() => {
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    try {
      ws.send(JSON.stringify({ type: "ping" }));
      if (pongTimer) clearTimeout(pongTimer);
      pongTimer = setTimeout(() => {
        console.log("[figma-bridge] relay pong timeout, reconnecting");
        try {
          ws?.close();
        } catch {}
      }, PONG_TIMEOUT_MS);
    } catch {
      try {
        ws?.close();
      } catch {}
    }
  }, HEARTBEAT_MS);
}

let lastStatus = "";

function setStatus(text: string, error = false) {
  const dot = document.getElementById("dot");
  const label = document.getElementById("text");
  if (dot) dot.className = error ? "err" : ws && ws.readyState === WebSocket.OPEN ? "ok" : "";
  if (label) label.textContent = text.replace(/^figma-bridge /, "");
  if (text === lastStatus) return;
  lastStatus = text;
  if (error) parent.postMessage({ pluginMessage: { source: "figma-bridge", type: "status", text, error } }, "*");
}

function setLast(method: string) {
  const el = document.getElementById("last");
  if (!el) return;
  const t = new Date();
  const hh = String(t.getHours()).padStart(2, "0");
  const mm = String(t.getMinutes()).padStart(2, "0");
  const ss = String(t.getSeconds()).padStart(2, "0");
  el.textContent = `· ${method} ${hh}:${mm}:${ss}`;
}

function sendSafe(payload: unknown) {
  if (!ws || ws.readyState !== WebSocket.OPEN) return false;
  try {
    ws.send(JSON.stringify(payload));
    return true;
  } catch (err) {
    console.log(`[figma-bridge] ws.send failed: ${err}`);
    return false;
  }
}

function connect() {
  clearReconnect();
  if (ws && (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING)) return;
  console.log(`[figma-bridge] dialing ${RELAY_URL}`);
  let sock: WebSocket;
  try {
    sock = new WebSocket(RELAY_URL);
  } catch (err) {
    console.log(`[figma-bridge] dial failed: ${err}`);
    setStatus("figma-bridge blocked: " + (err instanceof Error ? err.message : String(err)), true);
    scheduleReconnect();
    return;
  }
  ws = sock;

  sock.onopen = () => {
    if (ws !== sock) return;
    backoff = 500;
    console.log("[figma-bridge] relay connected");
    setStatus("figma-bridge connected");
    const dot = document.getElementById("dot");
    if (dot) dot.className = "ok";
    startHeartbeat();
  };

  sock.onmessage = (event) => {
    if (ws !== sock) return;
    let msg: { type?: unknown; id?: unknown; method?: unknown; params?: unknown };
    try {
      msg = JSON.parse(event.data);
    } catch {
      return;
    }
    if (!msg || typeof msg !== "object") return;
    if (msg.type === "pong") {
      if (pongTimer) {
        clearTimeout(pongTimer);
        pongTimer = null;
      }
      return;
    }
    if (typeof msg.id !== "number" || typeof msg.method !== "string") return;
    setLast(msg.method);
    parent.postMessage(
      {
        pluginMessage: {
          source: "figma-bridge",
          type: "request",
          id: msg.id,
          method: msg.method,
          params: msg.params ?? {},
        },
      },
      "*"
    );
  };

  sock.onclose = (event) => {
    if (ws !== sock) return;
    stopHeartbeat();
    ws = null;
    if (event.code === REPLACED_CODE) {
      clearReconnect();
      setStatus("figma-bridge moved to another Figma window");
      return;
    }
    console.log(`[figma-bridge] relay closed (${event.code}), retrying`);
    setStatus("figma-bridge relay unreachable, retrying\u2026", true);
    scheduleReconnect();
  };

  sock.onerror = () => {
    if (ws !== sock) return;
    try {
      sock.close();
    } catch {}
  };
}

function scheduleReconnect() {
  clearReconnect();
  const wait = backoff;
  backoff = Math.min(backoff * 2, MAX_BACKOFF_MS);
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    connect();
  }, wait);
}

window.onmessage = (event) => {
  if (event.source !== window.parent) return;
  const d = event.data && event.data.pluginMessage;
  if (!d || d.source !== "figma-bridge") return;
  if (d.type === "response") {
    if (!sendSafe({ id: d.id, ok: d.ok, result: d.result, error: d.error })) {
      setStatus("figma-bridge send failed, retrying\u2026", true);
    }
  } else if (d.type === "event") {
    sendSafe({ type: "event", name: d.name, count: d.count, nodes: d.nodes });
  }
};

connect();
