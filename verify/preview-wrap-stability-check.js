// BUG-117 回归：预览窗口固定 120 高，换行时旧字（首行文字）屏幕位置不得跳动。
// 用法：node verify/preview-wrap-stability-check.js
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const OUT = process.env.PREVIEW_WRAP_OUT || path.join(ROOT, '_tmp/preview-wrap-stability');
const PORT = 9364;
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
    '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${path.join(OUT, 'profile')}`, 'about:blank',
  ], { windowsHide: true });
  let ws;
  try {
    let page;
    for (let i = 0; i < 100; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page');
        if (page) break;
      } catch (_) {}
      await sleep(100);
    }
    if (!page) throw new Error('edge page not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: `window.__sent=[];window.ipc={postMessage:function(s){try{window.__sent.push(JSON.parse(s));}catch(e){}}};`,
    });
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 520, height: 120, deviceScaleFactor: 1, mobile: false,
    });
    await cdp.send('Page.navigate', { url: 'file:///D:/AAA/APP/Voicelet/app/ui/preview.html' });
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    for (let i = 0; i < 60; i++) {
      if (await ev(`typeof window.__pvArm === 'function' && typeof window.__pvPartial === 'function'`)) break;
      await sleep(100);
    }
    await ev(`
      window.__measure = function() {
        var txt = document.getElementById('txt');
        var win = document.getElementById('txtWindow');
        var card = document.querySelector('.card');
        var host = txt.querySelector('.pv-host');
        var firstTop = null;
        var w = document.createTreeWalker(host, NodeFilter.SHOW_TEXT);
        var n;
        while ((n = w.nextNode())) {
          if (n.textContent && n.textContent.trim()) {
            var r = document.createRange();
            r.setStart(n, 0); r.setEnd(n, 1);
            firstTop = +r.getBoundingClientRect().top.toFixed(2);
            break;
          }
        }
        var cr = card.getBoundingClientRect();
        var tr = win.getBoundingClientRect();
        var lh = parseFloat(getComputedStyle(txt).lineHeight) || 22.275;
        return {
          firstTop: firstTop,
          innerH: innerHeight,
          cardH: +cr.height.toFixed(2),
          txtWinH: +tr.height.toFixed(2),
          lines: Math.round(txt.getBoundingClientRect().height / lh),
          scrollH: win.scrollHeight,
          clientH: win.clientHeight,
          scrollTop: win.scrollTop,
        };
      };
      true;
    `);
    await ev(`window.__pvArm({}); window.__pvLevel(0.6); true`);
    await sleep(300);

    async function change(from, to, settle = 750) {
      await ev(`window.__pvPartial(${JSON.stringify('一'.repeat(from))}); true`);
      await sleep(settle);
      const before = JSON.parse(await ev(`JSON.stringify(window.__measure())`));
      const samples = JSON.parse(await ev(`(async function(){
        var out = [];
        var t0 = performance.now();
        window.__pvPartial(${JSON.stringify('一'.repeat(to))});
        while (performance.now() - t0 < 450) {
          out.push(window.__measure());
          await new Promise(function(r){ setTimeout(r, 8); });
        }
        out.push(window.__measure());
        return JSON.stringify(out);
      })()`));
      await sleep(250);
      const after = JSON.parse(await ev(`JSON.stringify(window.__measure())`));
      const tops = samples.map((s) => s.firstTop).filter((v) => typeof v === 'number');
      const unique = [...new Set(samples.map((s) => s.firstTop))];
      return {
        from, to, before, after,
        minTop: tops.length ? Math.min(...tops) : null,
        maxTop: tops.length ? Math.max(...tops) : null,
        uniqueTops: unique,
        maxDrift: tops.length ? +(Math.max(...tops) - Math.min(...tops)).toFixed(2) : null,
        stable: !!tops.length && Math.max(...tops) - Math.min(...tops) <= 1.0 &&
          Math.abs(after.firstTop - before.firstTop) <= 1.0,
      };
    }

    const grow12 = await change(30, 33);
    const grow23 = await change(63, 66);
    const shrink = await change(66, 33);
    const sent = JSON.parse(await ev(`JSON.stringify(window.__sent)`));
    const pvHs = sent.filter((x) => x && x.cmd === 'pvH');
    const heightOk = pvHs.length === 0 && [grow12, grow23, shrink].every((c) => c.before.innerH === 120 && c.after.innerH === 120);
    const cardGrow = grow12.before.cardH >= 74 && grow12.after.cardH > grow12.before.cardH + 4 &&
      grow23.after.cardH > grow23.before.cardH + 4 && shrink.after.cardH < shrink.before.cardH - 4;
    const ok = heightOk && cardGrow && grow12.stable && grow23.stable && shrink.stable;
    const result = { ok, heightOk, cardGrow, pvHCount: pvHs.length, grow12, grow23, shrink };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(500);
  }
})().catch((e) => { console.error('PREVIEW_WRAP_STABILITY_ERR', e && e.stack || String(e)); process.exit(1); });
