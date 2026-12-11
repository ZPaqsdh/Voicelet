const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, '_tmp/model-tip');
const PORT = 9405;
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const PROFILE = path.join(ROOT, '_tmp', `model-tip-profile-${process.pid}`);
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

function parseRows(value) {
  try { return JSON.parse(value); } catch (_) { return []; }
}

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  fs.rmSync(PROFILE, { recursive: true, force: true });
  const child = spawn(EDGE, [
    '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    '--hide-scrollbars',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${PROFILE}`,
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
    const { send } = cdp;
    const ev = async (expr) => {
      const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    const shot = async (name) => {
      const shot = await send('Page.captureScreenshot', { format: 'png', fromSurface: true });
      if (shot && shot.data) fs.writeFileSync(path.join(OUT, name), Buffer.from(shot.data, 'base64'));
    };
    const state = async () => JSON.parse(await ev(`JSON.stringify({
      hidden:document.getElementById('mtip').hidden,
      show:document.getElementById('mtip').classList.contains('show'),
      static:document.getElementById('mtip').classList.contains('static'),
      placement:document.getElementById('mtip').dataset.placement,
      name:document.getElementById('mtipName').textContent,
      tok:document.querySelectorAll('#mtip .tok').length,
      shown:document.querySelectorAll('#mtip .tok.in').length,
      caret:document.getElementById('mtipCaret').classList.contains('on'),
      busy:document.getElementById('mtip').getAttribute('aria-busy'),
      rect:(()=>{const r=document.getElementById('mtip').getBoundingClientRect();return {x:Math.round(r.x),y:Math.round(r.y),w:Math.round(r.width),h:Math.round(r.height)}})(),
      rows:[...document.querySelectorAll('#mprows .mrow')].map(r=>{const b=r.getBoundingClientRect();return {engine:r.dataset.engine,x:Math.round(b.x),y:Math.round(b.y),w:Math.round(b.width),h:Math.round(b.height)}})
    })`));
    const hover = async (engine) => {
      const rects = parseRows(await ev(`JSON.stringify([...document.querySelectorAll('#mprows .mrow')].map(r=>{const b=r.getBoundingClientRect();return {engine:r.dataset.engine,x:b.x,y:b.y,w:b.width,h:b.height}}))`));
      const row = rects.find((r) => r.engine === engine);
      if (!row) throw new Error(`row not found: ${engine}`);
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: row.x + row.w / 2, y: row.y + row.h / 2 });
    };
    const waitFor = async (fn, timeout = 3500) => {
      const start = Date.now();
      while (Date.now() - start < timeout) {
        const v = await fn();
        if (v) return v;
        await sleep(60);
      }
      return null;
    };

    await send('Runtime.enable');
    await send('Page.enable');
    await send('Emulation.setDeviceMetricsOverride', { width: 1180, height: 820, deviceScaleFactor: 1, mobile: false });
    for (let i = 0; i < 80; i++) {
      if (await ev(`typeof window.__realConfig==='function'&&typeof MTIP==='object'`)) break;
      await sleep(100);
    }
    await ev(`window.ipc={postMessage:function(){}};true`);
    const cfg = {
      onboarded: true,
      settings: { engine: 'sensevoice', reduce_motion: false, theme: 'light', desktop_preview: false },
      downloaded: { sensevoice: true, qwen: true, firered: true, preview: false },
      hotwords: [], packs: [], history: [], candidates: [], logs: [],
    };
    await ev(`window.__realConfig(${JSON.stringify(cfg)});goPage('p-set');true`);
    await sleep(250);
    await ev(`document.querySelector('#mpick').scrollIntoView({block:'center'});true`);
    await sleep(200);
    await ev(`mpToggle(true);true`);
    await sleep(350);

    const baselineRows = parseRows(await ev(`JSON.stringify([...document.querySelectorAll('#mprows .mrow')].map(r=>{const b=r.getBoundingClientRect();return {engine:r.dataset.engine,x:Math.round(b.x),y:Math.round(b.y),w:Math.round(b.width),h:Math.round(b.height)}}))`));
    await ev(`var q=document.getElementById('mpq');q.value='qwen';q.dispatchEvent(new Event('input',{bubbles:true}));true`);
    await sleep(260);
    const filtered = JSON.parse(await ev(`JSON.stringify({rows:document.querySelectorAll('#mprows .mrow').length,hidden:document.getElementById('mtip').hidden,show:document.getElementById('mtip').classList.contains('show')})`));
    await ev(`var q=document.getElementById('mpq');q.value='';q.dispatchEvent(new Event('input',{bubbles:true}));true`);
    await sleep(120);

    await hover('sensevoice');
    await sleep(520);
    const first = await state();
    await shot('01-stream-mid.png');
    await waitFor(async () => { const s = await state(); return s.shown === s.tok && s.tok > 0 && !s.busy && !s.caret; }, 3200);
    const firstDone = await state();

    await hover('qwen');
    await sleep(220);
    await ev(`applyReduceMotion(true);true`);
    await sleep(140);
    const midReduced = await state();
    await ev(`applyReduceMotion(false);true`);
    await sleep(100);
    const afterOff = await state();

    await hover('firered');
    await sleep(120);
    const moveEarly = await state();
    await waitFor(async () => { const s = await state(); return s.name === 'FireRedASR2-CTC' && s.shown === s.tok && s.tok > 0 && !s.busy; }, 1600);
    const moveDone = await state();

    await ev(`applyReduceMotion(true);true`);
    await sleep(150);
    await hover('qwen');
    await sleep(260);
    const reduced = await state();
    await shot('02-reduce-motion.png');

    await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }] });
    await ev(`applyReduceMotion(false);mpToggle(false);true`);
    await sleep(250);
    await ev(`mpToggle(true);true`);
    await sleep(250);
    await hover('qwen');
    await sleep(260);
    const osReduced = await state();

    await ev(`mpToggle(false);true`);
    await sleep(300);
    const closed = await state();

    await ev(`mpToggle(true);true`);
    await sleep(260);
    await ev(`document.querySelector('.mrow[data-engine="qwen"]').focus();true`);
    await sleep(150);
    const focusShow = await state();
    await ev(`document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));true`);
    await sleep(300);
    const escClosed = await state();

    const rows = first.rows;
    const rowsUnchanged = JSON.stringify(baselineRows) === JSON.stringify(rows);
    const result = {
      ok: filtered.rows === 1 && filtered.hidden && !filtered.show &&
        first.show && first.tok > 0 && !first.static && (first.shown < first.tok || first.busy || first.caret) &&
        firstDone.shown === firstDone.tok && firstDone.tok > 0 && !firstDone.busy && !firstDone.caret &&
        midReduced.show && midReduced.static && midReduced.tok === 0 && !midReduced.caret &&
        afterOff.static &&
        moveEarly.show && moveEarly.name === 'FireRedASR2-CTC' &&
        moveDone.shown === moveDone.tok && moveDone.tok > 0 && !moveDone.busy &&
        reduced.show && reduced.static && reduced.tok === 0 && !reduced.caret &&
        osReduced.show && osReduced.static && osReduced.tok === 0 && !osReduced.caret &&
        closed.hidden && focusShow.show && focusShow.name === 'Qwen3-ASR-0.6B' && escClosed.hidden && rowsUnchanged,
      baselineRows, filtered,
      first, firstDone, midReduced, afterOff, moveEarly, moveDone, reduced, osReduced, closed, focusShow, escClosed,
      rowsUnchanged,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(500);
  }
})().catch((e) => { console.error('MODEL_TIP_ERR', e && e.stack || String(e)); process.exit(1); });
