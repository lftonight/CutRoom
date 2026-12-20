#!/usr/bin/env node
/**
 * Builds crisp PNG brand assets, Tauri app icons, multi-resolution Windows .ico,
 * and a dark/light visual inspection sheet from docs/brand/cutroom-logo.svg.
 */
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, "..");
const svgPath = path.join(root, "docs", "brand", "cutroom-logo.svg");
const brandDir = path.join(root, "docs", "brand");
const iconDir = path.join(root, "src-tauri", "icons");
const EDGE = "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe";

const svgText = fs.readFileSync(svgPath, "utf8");
const svgB64 = Buffer.from(svgText, "utf8").toString("base64");
const svgDataUri = `data:image/svg+xml;base64,${svgB64}`;

async function cdpClient(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let seq = 0;
  const map = new Map();
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && map.has(m.id)) {
      const { res, rej } = map.get(m.id);
      map.delete(m.id);
      m.error ? rej(new Error(m.error.message)) : res(m.result);
    }
  };
  return {
    send: (method, params = {}) => new Promise((res, rej) => {
      const id = ++seq;
      map.set(id, { res, rej });
      ws.send(JSON.stringify({ id, method, params }));
    }),
    close: () => ws.close(),
  };
}

function packIco(pngEntries) {
  // Modern Vista+ ICO container with embedded PNG images (supports 16..256px cleanly)
  const count = pngEntries.length;
  const header = Buffer.alloc(6 + count * 16);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(count, 4);
  let offset = header.length;
  const chunks = [header];
  for (let i = 0; i < count; i++) {
    const { size, buf } = pngEntries[i];
    const p = 6 + i * 16;
    header.writeUInt8(size >= 256 ? 0 : size, p);
    header.writeUInt8(size >= 256 ? 0 : size, p + 1);
    header.writeUInt8(0, p + 2);
    header.writeUInt8(0, p + 3);
    header.writeUInt16LE(1, p + 4);
    header.writeUInt16LE(32, p + 6);
    header.writeUInt32LE(buf.length, p + 8);
    header.writeUInt32LE(offset, p + 12);
    offset += buf.length;
    chunks.push(buf);
  }
  return Buffer.concat(chunks);
}

async function main() {
  const port = 9688;
  const udd = path.join(process.env.TEMP || root, `cutroom_brand_${Date.now()}`);
  fs.mkdirSync(udd, { recursive: true });
  const edge = spawn(EDGE, [
    "--headless=new", "--disable-gpu-sandbox", "--hide-scrollbars",
    "--force-device-scale-factor=1", "--window-size=1280,720",
    `--user-data-dir=${udd}`, `--remote-debugging-port=${port}`, "about:blank",
  ], { stdio: "ignore" });

  try {
    let wsUrl = null;
    for (let i = 0; i < 50; i++) {
      await new Promise((r) => setTimeout(r, 120));
      try {
        const tabs = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
        const pg = tabs.find((t) => t.type === "page");
        if (pg?.webSocketDebuggerUrl) { wsUrl = pg.webSocketDebuggerUrl; break; }
      } catch {}
    }
    const cdp = await cdpClient(wsUrl);
    await cdp.send("Page.enable");
    await cdp.send("Runtime.enable");
    await cdp.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });

    async function renderPng(size) {
      await cdp.send("Emulation.setDeviceMetricsOverride", { width: size, height: size, deviceScaleFactor: 1, mobile: false });
      const html = `<!doctype html><html><body style="margin:0;padding:0;background:transparent;overflow:hidden;width:${size}px;height:${size}px;"><img src="${svgDataUri}" style="display:block;width:${size}px;height:${size}px;"/></body></html>`;
      await cdp.send("Page.setDocumentContent", { frameId: (await cdp.send("Page.getFrameTree")).frameTree.frame.id, html });
      await new Promise((r) => setTimeout(r, 80));
      const shot = await cdp.send("Page.captureScreenshot", { format: "png", omitBackground: true });
      return Buffer.from(shot.data, "base64");
    }

    const sizes = [512, 256, 128, 64, 48, 32, 16];
    const rendered = {};
    for (const sz of sizes) {
      rendered[sz] = await renderPng(sz);
    }

    fs.writeFileSync(path.join(brandDir, "cutroom-logo-512.png"), rendered[512]);
    fs.writeFileSync(path.join(iconDir, "256x256.png"), rendered[256]);
    fs.writeFileSync(path.join(iconDir, "128x128.png"), rendered[128]);
    fs.writeFileSync(path.join(iconDir, "32x32.png"), rendered[32]);
    fs.writeFileSync(
      path.join(iconDir, "icon.ico"),
      packIco([16, 32, 48, 64, 128, 256].map((size) => ({ size, buf: rendered[size] })))
    );

    // Render dark + light visual inspection sheet
    await cdp.send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 5, g: 5, b: 6, a: 1 } });
    await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1400, height: 760, deviceScaleFactor: 1, mobile: false });
    const previewHtml = `<!doctype html><html><head><style>
      *{box-sizing:border-box;margin:0;padding:0}
      body{width:1400px;height:760px;display:grid;grid-template-columns:1fr 1fr;font-family:-apple-system,"Segoe UI",sans-serif;}
      .panel{padding:54px;display:flex;flex-direction:column;justify-content:space-between;align-items:center;}
      .dark{background:#060608;color:#f5f5f7;}
      .light{background:#f5f5f7;color:#0a0a0d;}
      .lockup{display:flex;align-items:center;gap:22px;}
      .word{font-size:66px;font-weight:700;letter-spacing:-0.045em;}
      .row{display:flex;align-items:flex-end;gap:28px;}
      .sz{display:flex;flex-direction:column;align-items:center;gap:10px;font-size:13px;font-family:Consolas,monospace;}
      .sz span{opacity:.58;}
      .cap{font-size:14px;letter-spacing:.14em;text-transform:uppercase;opacity:.55;font-family:Consolas,monospace;}
    </style></head><body>
      <div class="panel dark">
        <div class="cap">DARK STUDIO THEME · BRAND MARK</div>
        <img src="${svgDataUri}" width="260" height="260"/>
        <div class="lockup"><img src="${svgDataUri}" width="84" height="84"/><span class="word">CutRoom</span></div>
        <div class="row">
          <div class="sz"><img src="${svgDataUri}" width="64" height="64"/><span>64px</span></div>
          <div class="sz"><img src="${svgDataUri}" width="40" height="40"/><span>40px</span></div>
          <div class="sz"><img src="${svgDataUri}" width="24" height="24"/><span>24px</span></div>
          <div class="sz"><img src="${svgDataUri}" width="18" height="18"/><span>18px</span></div>
        </div>
      </div>
      <div class="panel light">
        <div class="cap">LIGHT GITHUB / APP ICON THEME</div>
        <img src="${svgDataUri}" width="260" height="260" style="filter:drop-shadow(0 18px 40px rgba(0,0,0,0.22));"/>
        <div class="lockup"><img src="${svgDataUri}" width="84" height="84" style="filter:drop-shadow(0 8px 20px rgba(0,0,0,0.18));"/><span class="word">CutRoom</span></div>
        <div class="row">
          <div class="sz"><img src="${svgDataUri}" width="64" height="64"/><span>64px</span></div>
          <div class="sz"><img src="${svgDataUri}" width="40" height="40"/><span>40px</span></div>
          <div class="sz"><img src="${svgDataUri}" width="24" height="24"/><span>24px</span></div>
          <div class="sz"><img src="${svgDataUri}" width="18" height="18"/><span>18px</span></div>
        </div>
      </div>
    </body></html>`;
    await cdp.send("Page.setDocumentContent", { frameId: (await cdp.send("Page.getFrameTree")).frameTree.frame.id, html: previewHtml });
    await new Promise((r) => setTimeout(r, 120));
    const sheet = await cdp.send("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(path.join(brandDir, "cutroom-logo-preview.png"), Buffer.from(sheet.data, "base64"));

    cdp.close();
    console.log("BRAND_ICONS_BUILT_OK");
  } finally {
    edge.kill();
    try { fs.rmSync(udd, { recursive: true, force: true }); } catch {}
  }
}
main().catch((e) => { console.error(e); process.exit(1); });
