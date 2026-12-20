#!/usr/bin/env node
/**
 * CutRoom v0.7.0 Studio — Auto-Launch + Multi-Session stdio-to-HTTP MCP Bridge.
 *
 * Features:
 * - Zero manual double-clicking: automatically spawns `cutroom.exe` (in `--background`
 *   or `--headless` mode) if the local Studio server is not yet running.
 * - True multi-agent isolation: pass `--session <id>` (or env `CUTROOM_SESSION`) and
 *   `--agent <name>` (or env `CUTROOM_AGENT_NAME`) so multiple AI agents edit & export
 *   concurrently without interfering with each other.
 */
import readline from "node:readline";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));

function parseArg(flag) {
  const idx = process.argv.indexOf(flag);
  if (idx >= 0 && process.argv[idx + 1]) return process.argv[idx + 1];
  const prefix = `${flag}=`;
  const hit = process.argv.find((a) => a.startsWith(prefix));
  return hit ? hit.slice(prefix.length) : undefined;
}

const RAW_URL = parseArg("--url") || process.env.CUTROOM_MCP_URL || "http://127.0.0.1:47920/mcp";
const HEADLESS =
  process.argv.includes("--headless") ||
  process.env.CUTROOM_HEADLESS === "1" ||
  process.env.CUTROOM_HEADLESS === "true";
const AUTO_LAUNCH = process.env.CUTROOM_AUTO_LAUNCH !== "0";
const SESSION_ID =
  parseArg("--session") ||
  process.env.CUTROOM_SESSION ||
  (process.env.CUTROOM_AUTO_SESSION === "1" ? `agent-${process.pid}` : "");
const AGENT_NAME = parseArg("--agent") || process.env.CUTROOM_AGENT_NAME || "";

const parsedUrl = new URL(RAW_URL);
if (SESSION_ID && !parsedUrl.searchParams.has("session")) {
  parsedUrl.searchParams.set("session", SESSION_ID);
}
const ENDPOINT = parsedUrl.toString();
const HEALTH_URL = `${parsedUrl.origin}/health`;

function findCutRoomExe() {
  const candidates = [
    process.env.CUTROOM_EXE,
    path.resolve(__dirname, "../cutroom.exe"),
    path.resolve(__dirname, "./cutroom.exe"),
    path.resolve(__dirname, "../src-tauri/target/release/cutroom.exe"),
    path.resolve(__dirname, "../src-tauri/target/debug/cutroom.exe"),
  ].filter(Boolean);
  for (const c of candidates) {
    try {
      if (fs.existsSync(c)) return c;
    } catch {
      /* ignore */
    }
  }
  return null;
}

async function isOnline() {
  try {
    const res = await fetch(HEALTH_URL, { signal: AbortSignal.timeout(1200) });
    if (!res.ok) return false;
    const j = await res.json();
    return !!j?.ok;
  } catch {
    return false;
  }
}

let launchPromise = null;

async function ensureCutRoomRunning() {
  if (await isOnline()) return true;
  if (!AUTO_LAUNCH) return false;
  if (launchPromise) return launchPromise;

  launchPromise = (async () => {
    const exe = findCutRoomExe();
    if (!exe) return false;
    const port = parsedUrl.port || "47920";
    const args = ["--port", port, HEADLESS ? "--headless" : "--background"];
    const child = spawn(exe, args, {
      detached: true,
      stdio: "ignore",
      windowsHide: HEADLESS,
    });
    child.unref();

    for (let i = 0; i < 40; i++) {
      await new Promise((r) => setTimeout(r, 250));
      if (await isOnline()) return true;
    }
    return false;
  })();

  try {
    return await launchPromise;
  } finally {
    launchPromise = null;
  }
}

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
    await ensureCutRoomRunning();
    const headers = { "Content-Type": "application/json" };
    if (SESSION_ID) headers["X-CutRoom-Session"] = SESSION_ID;
    if (AGENT_NAME) headers["X-CutRoom-Agent-Name"] = AGENT_NAME;

    const res = await fetch(ENDPOINT, {
      method: "POST",
      headers,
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
          message: `Cannot reach CutRoom at ${ENDPOINT} (auto-launch failed or cutroom.exe not found). (${err.message})`,
        },
      };
      process.stdout.write(JSON.stringify(errorResp) + "\n");
    }
  }
});
