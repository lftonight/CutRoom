#!/usr/bin/env node
/**
 * CutRoom stdio-to-HTTP MCP bridge.
 * Allows stdio-only MCP clients (e.g., Claude Desktop / Codex CLI)
 * to talk directly to a running CutRoom instance at http://127.0.0.1:47920/mcp.
 */
import readline from "node:readline";

const ENDPOINT = process.env.CUTROOM_MCP_URL || "http://127.0.0.1:47920/mcp";

const rl = readline.createInterface({
  input: process.stdin,
  crlfDelay: Infinity,
});

rl.on("line", async (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  let req;
  try {
    req = JSON.parse(trimmed);
  } catch {
    return;
  }

  try {
    const res = await fetch(ENDPOINT, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(req),
    });
    if (res.status === 202 || res.status === 204) return;
    const text = await res.text();
    if (text.trim()) {
      process.stdout.write(text.trim() + "\n");
    }
  } catch (err) {
    if (req.id !== undefined) {
      const errorResp = {
        jsonrpc: "2.0",
        id: req.id,
        error: {
          code: -32000,
          message: `Cannot reach CutRoom at ${ENDPOINT}. Please launch CutRoom first. (${err.message})`,
        },
      };
      process.stdout.write(JSON.stringify(errorResp) + "\n");
    }
  }
});
