/**
 * figma-bridge MCP server entry: JSON-RPC over stdio, tools in src/tools/.
 */

import { handle } from "./mcp";
import { log } from "./logger";

const decoder = new TextDecoder();
let buffer = "";
let stdinEnded = false;
let inFlight = 0;

function maybeExit() {
  if (stdinEnded && inFlight === 0) process.exit(0);
}

process.stdin.on("data", (chunk) => {
  buffer += decoder.decode(chunk, { stream: true });
  let newline: number;
  while ((newline = buffer.indexOf("\n")) >= 0) {
    const line = buffer.slice(0, newline).trim();
    buffer = buffer.slice(newline + 1);
    if (!line) continue;
    let parsed: unknown;
    try {
      parsed = JSON.parse(line);
    } catch {
      process.stdout.write(
        JSON.stringify({ jsonrpc: "2.0", id: null, error: { code: -32700, message: "parse error" } }) +
          "\n",
      );
      continue;
    }
    inFlight++;
    const reqId =
      parsed && typeof parsed === "object" && "id" in parsed ? (parsed as any).id : null;
    handle(parsed)
      .then((out) => {
        if (out !== undefined) process.stdout.write(JSON.stringify(out) + "\n");
      })
      .catch((e) => {
        log.error("handler crashed", { error: String(e) });
        if (reqId !== null && reqId !== undefined) {
          process.stdout.write(
            JSON.stringify({
              jsonrpc: "2.0",
              id: reqId,
              error: { code: -32603, message: e instanceof Error ? e.message : String(e) },
            }) + "\n",
          );
        }
      })
      .finally(() => {
        inFlight--;
        maybeExit();
      });
  }
});

process.stdin.on("end", () => {
  stdinEnded = true;
  maybeExit();
});

log.info("figma-bridge mcp server started");