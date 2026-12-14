const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, 'docs/evidence/2026-12-08-reduce-motion');
const PORT = 9376;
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
    `--user-data-dir=${path.join(ROOT, '_tmp', 'reduce-motion-profile')}`,
    'file:///D:/AAA/APP/Voicelet/app/ui/index.html',
  ], { windowsHide: true });
  let ws;
  try {
    let page;
    for (let i = 0; i < 120; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page' && t.url.includes('index.html'));
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('index page target not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: `window.__sent=[];window.ipc={postMessage:function(s){window.__sent.push(JSON.parse(s));}};`,
    });
    await cdp.send('Page.reload');
    await sleep(600);
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    for (let i = 0; i < 60; i++) {
      if (await ev(`typeof window.__realConfig==='function' && typeof window.applyReduceMotion==='function'`)) break;
      await sleep(100);
    }
    const navBefore = await ev(`getComputedStyle(document.querySelector('.navitem')).transitionDuration`);
    await ev(`window.__realConfig({settings:{reduce_motion:true}});true`);
    await sleep(120);
    const index = JSON.parse(await ev(`(() => {
      const nav = document.querySelector('.navitem');
      const box = document.createElement('span');
      box.dataset.v = '0';
      roll(box, 42, '');
      return JSON.stringify({
        cls: document.documentElement.classList.contains('reduce-motion'),
        checked: document.querySelector('#sw-reduce-motion').checked,
        rm: window.__reduceMotion,
        navTransition: getComputedStyle(nav).transitionDuration,
        rollText: box.textContent
      });
    })()`));

    await cdp.send('Page.navigate', { url: 'file:///D:/AAA/APP/Voicelet/app/ui/preview.html' });
    for (let i = 0; i < 80; i++) {
      if (await ev(`typeof window.__pvReduceMotion==='function' && !!document.querySelector('.rec-shape')`)) break;
      await sleep(100);
    }
    const previewOff = JSON.parse(await ev(`(() => {
      window.__pvReduceMotion(false);
      const s = document.querySelector('.rec-shape');
      return JSON.stringify({ anims: s.getAnimations().length, name: getComputedStyle(s).animationName });
    })()`));
    await ev(`window.__pvReduceMotion(true);true`);
    await sleep(120);
    const previewOn = JSON.parse(await ev(`(() => {
      const s = document.querySelector('.rec-shape');
      const sp = document.createElement('span');
      sp.className = 'sw set';
      sp.textContent = 'x';
      document.querySelector('#txt').appendChild(sp);
      const swTrans = getComputedStyle(sp).transitionDuration;
      sp.remove();
      return JSON.stringify({
        anims: s.getAnimations().length,
        name: getComputedStyle(s).animationName,
        cls: document.documentElement.classList.contains('reduce-motion'),
        swTrans
      });
    })()`));

    const result = {
      ok: index.cls && index.checked && index.rm === true && index.rollText === '42' &&
        parseFloat(index.navTransition) === 0 && parseFloat(navBefore) > 0 &&
        previewOff.anims > 0 && /recbreathe/.test(previewOff.name) &&
        previewOn.anims === 0 && previewOn.name === 'none' && previewOn.cls &&
        previewOn.swTrans.split(',').some((v) => parseFloat(v) > 0),
      index,
      indexNavTransitionBefore: navBefore,
      previewOff,
      previewOn,
    };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(600);
  }
})().catch((e) => { console.error('REDUCE_MOTION_ERR', e && e.stack || String(e)); process.exit(1); });
