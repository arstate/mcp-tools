/**
 * figma-bridge relay daemon.
 *
 * Owns ws://127.0.0.1:4395. The Figma plugin connects as /plugin; MCP server
 * instances connect as /server and forward tool calls to the plugin through
 * here. Runs as a detached daemon so several aster sessions can share one
 * plugin connection and the MCP server never hits EADDRINUSE.
 *
 * Start with: bun server/relay.ts (or let server/index.ts spawn it)
 */

const PORT = 4395;
const HOST = "127.0.0.1";
const REPLACED_CODE = 4001;

let pluginSocket: any = null;
let lastSelection: { nodes: any[]; count?: number; at: number } | null = null;

type Client = { ws: any };
const clients = new Set<Client>();

type Pending = {
  resolve: (value: unknown) => void;
  reject: (err: Error) => void;
  timer: ReturnType<typeof setTimeout>;
};

// Calls the relay itself forwards on behalf of clients (ping).
const pending = new Map<number, Pending>();
let nextCallId = 1;

function rejectAllPending(err: Error) {
  for (const [, p] of pending) {
    clearTimeout(p.timer);
    p.reject(err);
  }
  pending.clear();
}

function send(ws: any, msg: unknown): boolean {
  try {
    ws.send(JSON.stringify(msg));
    return true;
  } catch (err) {
    console.log(`[relay] send failed: ${err instanceof Error ? err.message : String(err)}`);
    return false;
  }
}

Bun.serve({
  port: PORT,
  hostname: HOST,
  fetch(req, srv) {
    const url = new URL(req.url);
    if (url.pathname !== "/plugin" && url.pathname !== "/server") {
      return new Response("figma-bridge relay\n", { status: 200 });
    }
    const origin = req.headers.get("origin");
    if (url.pathname === "/server" && origin && /^https?:\/\//i.test(origin)) {
      return new Response("forbidden origin", { status: 403 });
    }
    const ok = srv.upgrade(req, { data: { role: url.pathname === "/plugin" ? "plugin" : "server" } });
    if (!ok) return new Response("upgrade failed", { status: 400 });
    return undefined;
  },
  websocket: {
    idleTimeout: 120,
    sendPings: true,
    maxPayloadLength: 64 * 1024 * 1024,
    open(ws: any) {
      const role = ws.data.role;
      console.log(`[relay] ${role} connected`);
      if (role === "plugin") {
        // One plugin at a time: a new one replaces the old.
        if (pluginSocket && pluginSocket !== ws) {
          rejectAllPending(new Error("Figma plugin replaced by a newer window. Retry."));
          try {
            pluginSocket.close(REPLACED_CODE, "replaced by a newer plugin window");
          } catch {}
        }
        pluginSocket = ws;
      } else {
        clients.add({ ws });
        if (lastSelection) {
          send(ws, { event: "selectionchange", nodes: lastSelection.nodes, count: lastSelection.count });
        }
      }
    },
    async message(ws: any, raw: string | ArrayBuffer) {
      const role = ws.data.role;
      let msg: any;
      try {
        msg = JSON.parse(String(raw));
      } catch {
        return;
      }
      if (!msg || typeof msg !== "object") return;

      if (role === "plugin") {
        if (msg.type === "ping") {
          send(ws, { type: "pong" });
          return;
        }
        // Unsolicited push from the plugin: {type:"event", name, nodes}
        if (msg.type === "event") {
          if (msg.name === "selectionchange") {
            const nodes = Array.isArray(msg.nodes) ? msg.nodes : [];
            const count = typeof msg.count === "number" ? msg.count : nodes.length;
            lastSelection = { nodes, count, at: Date.now() };
            for (const c of [...clients]) {
              if (!send(c.ws, { event: "selectionchange", nodes, count })) {
                clients.delete(c);
              }
            }
          }
          return;
        }
        // Result of a forwarded call: {id, ok, result?, error?}
        const entry = pending.get(msg.id);
        if (!entry) return;
        pending.delete(msg.id);
        clearTimeout(entry.timer);
        if (msg.ok) entry.resolve(msg.result);
        else entry.reject(new Error(msg.error ?? "unknown plugin error"));
        return;
      }

      // Server client: {cid, method, params} -> forward to plugin
      if (typeof msg.cid !== "number" || typeof msg.method !== "string") return;
      if (!pluginSocket || pluginSocket.readyState !== 1) {
        send(ws, {
          cid: msg.cid,
          ok: false,
          error:
            "Figma is not connected. Open the Figma desktop app, open the file, then run the figma-bridge plugin from Plugins > Development.",
        });
        return;
      }
      const id = nextCallId++;
      if (!send(pluginSocket, { id, method: msg.method, params: msg.params })) {
        send(ws, {
          cid: msg.cid,
          ok: false,
          error: "Failed to forward call to Figma plugin. Re-run the plugin and retry.",
        });
        return;
      }
      const timer = setTimeout(() => {
        pending.delete(id);
        send(ws, { cid: msg.cid, ok: false, error: `Figma call ${msg.method} timed out after 120s` });
      }, 120_000);
      pending.set(id, {
        resolve: (result) => send(ws, { cid: msg.cid, ok: true, result }),
        reject: (err) => send(ws, { cid: msg.cid, ok: false, error: err.message }),
        timer,
      });
    },
    close(ws: any, code: number, reason: string) {
      console.log(`[relay] ${ws.data.role} disconnected (code=${code}, reason=${reason || "-"})`);
      if (ws.data.role === "plugin") {
        if (pluginSocket === ws) {
          pluginSocket = null;
          lastSelection = null;
          rejectAllPending(new Error(`Figma disconnected mid-call (code=${code}). Re-run the plugin and retry.`));
        }
      } else {
        for (const c of clients) if (c.ws === ws) clients.delete(c);
      }
    },
  },
});
