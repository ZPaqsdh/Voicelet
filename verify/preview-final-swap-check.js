const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, 'docs/evidence/2026-12-08-preview-sync');
const PORT = 9384;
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
    ws.onerror = () => reject(new Error('WebSocket error'));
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
    '--headless=new',
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${path.join(ROOT, '_tmp', 'preview-final-swap-profile')}`,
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
      if (await ev(`typeof window.__pvArm==='function' && typeof window.__pvFinal==='function' && typeof window.__pvReduceMotion==='function'`)) break;
      await sleep(100);
    }

    await ev(`window.__pvReduceMotion(false);window.__pvArm({});window.__pvPartial('前文很好，今天天气不错');true`);
    await sleep(120);
    await ev(`window.__pvFinalizing('快速结果 · 正在校对…');true`);
    const metaDuring = await ev(`document.querySelector('#meta').textContent`);
    await ev(`window.__pvFinal({text:'千问很好，今天天气不错。',hot:[],weak:[]});true`);
    const swapA = JSON.parse(await ev(`(() => {
      const old = document.querySelector('.swap-old');
      return JSON.stringify({
        oldCount: document.querySelectorAll('.swap-old').length,
        oldText: old ? old.textContent : '',
        finalText: document.querySelector('#txt').textContent,
        finalNew: document.querySelector('#txt').classList.contains('final-new'),
        meta: document.querySelector('#meta').textContent
      });
    })()`));
    await sleep(360);
    const swapACleared = JSON.parse(await ev(`JSON.stringify({
      oldCount: document.querySelectorAll('.swap-old').length,
      finalNew: document.querySelector('#txt').classList.contains('final-new')
    })`));

    await ev(`window.__pvReduceMotion(true);window.__pvArm({});window.__pvPartial('旧文字');window.__pvFinal({text:'新文字',hot:[],weak:[]});true`);
    const swapB = JSON.parse(await ev(`JSON.stringify({
      oldCount: document.querySelectorAll('.swap-old').length,
      finalText: document.querySelector('#txt').textContent,
      cls: document.documentElement.classList.contains('reduce-motion')
    })`));
    await sleep(360);
    const swapBCleared = await ev(`document.querySelectorAll('.swap-old').length`);

    await ev(`window.__pvReduceMotion(false);window.__pvArm({});window.__pvFinalizing('正在识别…');window.__pvFinal({text:'只有定稿',hot:[],weak:[]});true`);
    const swapC = JSON.parse(await ev(`JSON.stringify({
      oldCount: document.querySelectorAll('.swap-old').length,
      finalText: document.querySelector('#txt').textContent
    })`));

    const result = {
      ok: metaDuring === '快速结果 · 正在校对…' &&
        swapA.oldCount === 1 && swapA.oldText.includes('前文很好') &&
        swapA.finalText.includes('千问很好') && swapA.finalNew === true &&
        swapACleared.oldCount === 0 && swapACleared.finalNew === false &&
        swapB.oldCount === 1 && swapB.finalText === '新文字' && swapB.cls === true &&
        swapBCleared === 0 &&
        swapC.oldCount === 0 && swapC.finalText === '只有定稿',
      metaDuring,
      swapA,
      swapACleared,
      swapB,
      swapBCleared,
      swapC,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(600);
  }
})().catch((e) => { console.error('PREVIEW_FINAL_SWAP_ERR', e && e.stack || String(e)); process.exit(1); });
