const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, 'docs/evidence/2026-12-08-preview-draft');
const PORT = 9386;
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
    `--user-data-dir=${path.join(ROOT, '_tmp', 'preview-draft-profile')}`,
    'file:///D:/AAA/APP/Voicelet/app/ui/preview.html',
  ], { windowsHide: true });
  let ws;
  try {
    let page;
    for (let i = 0; i < 120; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page' && t.title === 'Voicelet Preview');
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('preview target not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    for (let i = 0; i < 60; i++) {
      if (await ev(`typeof window.__pvDraft==='function' && typeof window.__pvFinal==='function'`)) break;
      await sleep(100);
    }
    await ev(`window.__pvArm({});window.__pvPartial('前');window.__pvFinalizing('快速结果 · 正在校对…');true`);
    const before = JSON.parse(await ev(`JSON.stringify({text:document.querySelector('#txt').textContent,state:document.querySelector('.card').dataset.state})`));
    await ev(`window.__pvDraft('前文很好，今天天气不错');true`);
    const draft = JSON.parse(await ev(`JSON.stringify({text:document.querySelector('#txt').textContent,meta:document.querySelector('#meta').textContent,state:document.querySelector('.card').dataset.state})`));
    await ev(`window.__pvFinal({text:'千问很好，今天天气不错。',hot:[],weak:[]});true`);
    const final = JSON.parse(await ev(`JSON.stringify({text:document.querySelector('#txt').textContent,state:document.querySelector('.card').dataset.state,old:document.querySelectorAll('.swap-old').length})`));
    await ev(`window.__pvDraft('旧草稿不应覆盖定稿');true`);
    const late = JSON.parse(await ev(`JSON.stringify({text:document.querySelector('#txt').textContent,state:document.querySelector('.card').dataset.state})`));

    // 无 partial 路径：停录后 live final 有字，也必须显示草稿
    await ev(`window.__pvArm({msg:'正在听…'});window.__pvFinalizing('识别中…');true`);
    await ev(`window.__pvDraft('无 partial 也有草稿');true`);
    const noPartial = JSON.parse(await ev(`JSON.stringify({text:document.querySelector('#txt').textContent,meta:document.querySelector('#meta').textContent,state:document.querySelector('.card').dataset.state})`));

    const result = {
      ok: before.text === '前' && before.state === 'finalizing' &&
        draft.text === '前文很好，今天天气不错' && draft.meta === '快速结果 · 正在校对…' && draft.state === 'finalizing' &&
        final.text === '千问很好，今天天气不错。' && final.state === 'correcting' && final.old === 1 &&
        late.text === '千问很好，今天天气不错。' && late.state === 'correcting' &&
        noPartial.text === '无 partial 也有草稿' && noPartial.meta === '快速结果 · 正在校对…' && noPartial.state === 'finalizing',
      before, draft, final, late, noPartial,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(600);
  }
})().catch((e) => { console.error('PREVIEW_DRAFT_ERR', e && e.stack || String(e)); process.exit(1); });
