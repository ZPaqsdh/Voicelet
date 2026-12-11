const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, '_tmp/pack-import');
const PORT = 9402;
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function connect(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    let id = 0;
    const pending = new Map();
    const send = (method, params = {}) => new Promise((res, rej) => {
      const mid = ++id;
      pending.set(mid, { res, rej });
      ws.send(JSON.stringify({ id: mid, method, params }));
    });
    ws.onopen = () => resolve({ ws, send });
    ws.onerror = () => reject(new Error('ws'));
    ws.onmessage = (ev) => {
      const m = JSON.parse(ev.data);
      if (m.id && pending.has(m.id)) {
        const { res, rej } = pending.get(m.id);
        pending.delete(m.id);
        if (m.error) rej(new Error(JSON.stringify(m.error)));
        else res(m.result);
      }
    };
  });
}

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const child = spawn(EDGE, [
    '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${path.join(ROOT, '_tmp', 'pack-import-profile')}`,
    'file:///D:/AAA/APP/Voicelet/app/ui/index.html',
  ], { windowsHide: true });
  let ws;
  try {
    let page;
    for (let i = 0; i < 120; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page' && (t.title || '').includes('Voicelet'));
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('Voicelet page not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    for (let i = 0; i < 80; i++) {
      if (await ev(`typeof window.__realConfig==='function' && typeof window.parsePack==='function' && typeof window.importPackText==='function'`)) break;
      await sleep(100);
    }
    const cfg = {
      onboarded: true,
      settings: { engine: 'sensevoice', desktop_preview: false, reduce_motion: false },
      hotwords: [], history: [], candidates: [], downloaded: {}, logs: [],
    };
    await ev(`window.__realConfig(${JSON.stringify(cfg)});window.confirm=function(){return true;};true`);
    const sample = fs.readFileSync(path.join(ROOT, 'packs/example-ai.vpack'), 'utf8');
    const imported = await ev(`(function(){var r=importPackText(${JSON.stringify(sample)},true);return {ok:r.ok,added:r.added,skipped:r.skipped,name:r.pack&&r.pack.meta.name,count:S.hotwords.length,src:(S.hotwords[0]||{}).src};})()`);
    const badText = '# voicelet-pack\tv1\n# name\tX\n# mode\tsuggest\n千问\t\t\t0\tAI';
    const bad = await ev(`(function(){var p=parsePack(${JSON.stringify(badText)});return {header:p.header,errors:p.errors};})()`);
    const result = {
      ok: imported.ok && imported.added === 13 && imported.count === 13 &&
        String(imported.src || '').includes('词包:AI / 开发术语（示例）@1') &&
        bad.header === true && bad.errors.some((e) => e.includes('suggest')),
      imported, bad,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(500);
  }
})().catch((e) => { console.error('PACK_IMPORT_ERR', e && e.stack || String(e)); process.exit(1); });
