const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, '_tmp/pinyin-search');
const PORT = 9401;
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
    `--user-data-dir=${path.join(ROOT, '_tmp', 'pinyin-search-profile')}`,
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
      if (await ev(`typeof window.__realConfig==='function' && typeof window.renderSearch==='function'`)) break;
      await sleep(100);
    }
    const cfg = {
      onboarded: true,
      settings: { engine: 'sensevoice', desktop_preview: false, reduce_motion: false },
      hotwords: [
        { word: '千问', wrong: '', py: 'qian wen', src: '手动', ci: false },
        { word: '上班时间', wrong: '放时间', py: 'shang ban shi jian', src: '手动', ci: false },
        { word: 'GitHub', wrong: '', py: '', src: '手动', ci: false },
      ],
      history: [], candidates: [], downloaded: {}, logs: [],
    };
    await ev(`window.__realConfig(${JSON.stringify(cfg)});true`);
    const search = async (q) => {
      await ev(`document.getElementById('hsearch').value=${JSON.stringify(q)};renderSearch();true`);
      return await ev(`document.getElementById('lsrch').textContent`);
    };
    const qianwen = await search('qianwen');
    const qw = await search('qw');
    const han = await search('千问');
    const result = {
      ok: qianwen.includes('千问') && qianwen.includes('命中 1 条') &&
        qw.includes('千问') && qw.includes('命中 1 条') &&
        han.includes('千问') && han.includes('命中 1 条'),
      qianwen, qw, han,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(500);
  }
})().catch((e) => { console.error('PINYIN_SEARCH_ERR', e && e.stack || String(e)); process.exit(1); });
