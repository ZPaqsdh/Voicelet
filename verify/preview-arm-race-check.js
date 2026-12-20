const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, '_tmp/preview-arm-race');
const PORT = 9391;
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
    `--user-data-dir=${path.join(ROOT, '_tmp', 'preview-arm-race-profile')}`,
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
      if (await ev(`typeof window.__pvArm==='function' && typeof window.__pvPartial==='function' && typeof window.__pvDraft==='function'`)) break;
      await sleep(100);
    }
    const snap = async () => JSON.parse(await ev(`JSON.stringify({
      text:document.querySelector('#txt').textContent,
      meta:document.querySelector('#meta').textContent,
      state:document.querySelector('.card').dataset.state,
      pvout:document.querySelector('.card').classList.contains('pvout')
    })`));

    // 1) 隐藏动画进行中重新 arm，随后 partial：旧 hide 定时器不得把新句藏掉
    await ev(`window.__pvArm({msg:'正在听…'});window.__pvHide();true`);
    await sleep(50);
    await ev(`window.__pvArm({msg:'正在听…'});window.__pvPartial('你好');true`);
    await sleep(260);
    const s1 = await snap();

    // 2) hide 后立刻 arm：180ms 后必须还是 armed，不能回到 hidden
    await ev(`window.__pvHide();window.__pvArm({msg:'正在听…'});true`);
    await sleep(260);
    const s2 = await snap();

    // 3) 页面晚到：state=hidden 时收到 partial，应自动恢复并显示
    await ev(`window.__pvArm({msg:'正在听…'});window.__pvHide();window.__pvPartial('晚到');true`);
    await sleep(260);
    const s3 = await snap();

    // 4) 录音阶段草稿可见（P1-1 的前端部分）
    await ev(`window.__pvArm({msg:'正在听…'});window.__pvPartial('前');window.__pvDraft('前文很好');true`);
    await sleep(120);
    const s4 = await snap();

    // 5) 还没出字时也要有闪烁光标，用户知道它在听
    await ev(`window.__pvArm({msg:'正在听…'});true`);
    await sleep(80);
    const s5 = JSON.parse(await ev(`JSON.stringify({
      caret:!!document.querySelector('#txt [data-slot="streaming-response-caret"]'),
      anim:document.querySelector('#txt [data-slot="streaming-response-caret"]')?getComputedStyle(document.querySelector('#txt [data-slot="streaming-response-caret"]')).animationName:'',
      text:document.querySelector('#txt').textContent,
      state:document.querySelector('.card').dataset.state
    })`));

    // 6) 停录后等离线定稿的 1–2 秒，也要有光标
    await ev(`window.__pvFinalizing('识别中…');true`);
    await sleep(80);
    const s6 = JSON.parse(await ev(`JSON.stringify({
      caret:!!document.querySelector('#txt [data-slot="streaming-response-caret"]'),
      anim:document.querySelector('#txt [data-slot="streaming-response-caret"]')?getComputedStyle(document.querySelector('#txt [data-slot="streaming-response-caret"]')).animationName:'',
      state:document.querySelector('.card').dataset.state
    })`));

    const result = {
      ok: s1.text.includes('你好') && s1.state !== 'hidden' && !s1.pvout &&
        s2.state === 'armed' && !s2.pvout &&
        s3.text.includes('晚到') && (s3.state === 'listening' || s3.state === 'armed') && !s3.pvout &&
        s4.text.includes('前文很好') && s4.meta === '' &&
        s5.caret && s5.anim !== 'none' && s5.text === '' && s5.state === 'armed' &&
        s6.caret && s6.anim !== 'none' && s6.state === 'finalizing',
      s1, s2, s3, s4, s5, s6,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(600);
  }
})().catch((e) => { console.error('PREVIEW_ARM_RACE_ERR', e && e.stack || String(e)); process.exit(1); });
