const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, '_tmp/pack-page');
const PORT = 9403;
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
    `--user-data-dir=${path.join(ROOT, '_tmp', `pack-page-profile-${process.pid}`)}`,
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
      if (await ev(`typeof window.__realConfig==='function' && typeof window.renderPacks==='function'`)) break;
      await sleep(100);
    }
    const cfg = {
      onboarded: true,
      settings: { engine: 'sensevoice', desktop_preview: false, reduce_motion: false },
      hotwords: [],
      packs: [
        { id: 'base-chat', name: '基础聊天', version: '1', source: 'builtin', enabled: true, count: 3, description: '内置', mode: 'replace' },
        { id: 'base-office', name: '办公常用', version: '1', source: 'builtin', enabled: true, count: 2, description: '内置', mode: 'replace' },
        { id: 'user-one', name: '自定义', version: '2', source: 'user', enabled: false, count: 4, description: '导入', mode: 'replace' },
      ],
      history: [], candidates: [], downloaded: {}, logs: [],
    };
    await ev(`window.__realConfig(${JSON.stringify(cfg)});goPage('p-packs');true`);
    await sleep(250);
    const view = JSON.parse(await ev(`JSON.stringify({
      summary:document.getElementById('pack-summary').textContent,
      rows:document.querySelectorAll('#pack-body tr').length,
      deleteButtons:Array.from(document.querySelectorAll('#pack-body button')).filter(function(b){return b.textContent==='删除';}).length,
      viewButtons:Array.from(document.querySelectorAll('#pack-body button')).filter(function(b){return b.textContent==='查看词条';}).length
    })`));
    await ev(`window.__packEntries({meta:{name:'基础聊天',version:'1',source:'builtin',description:'内置'},entries:[{word:'千问',wrong:'前文',py:'qian wen',fuzzy:false}]},null);true`);
    const detail = JSON.parse(await ev(`JSON.stringify({
      hidden:document.getElementById('pack-detail').hidden,
      title:document.getElementById('pack-detail-title').textContent,
      body:document.getElementById('pack-detail-body').textContent
    })`));
    const guide = await ev(`JSON.stringify({help:document.body.textContent.includes('拼音由程序自动生成'), models:document.body.textContent.includes('模型支持情况'), preview:document.body.textContent.includes('流式预览 X-ASR')})`);
    const result = {
      ok: view.summary.includes('基础 2') && view.summary.includes('自定义 1') && view.summary.includes('已启用 2') && view.summary.includes('共 5 词') &&
        view.rows === 3 && view.deleteButtons === 1 && view.viewButtons === 3 &&
        detail.hidden === false && detail.title.includes('基础聊天') && detail.body.includes('千问') && detail.body.includes('精确') &&
        JSON.parse(guide).help && JSON.parse(guide).models && JSON.parse(guide).preview,
      view, detail, guide,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(500);
  }
})().catch((e) => { console.error('PACK_PAGE_ERR', e && e.stack || String(e)); process.exit(1); });
