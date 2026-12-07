// Headless Edge check for docs/architecture/voicelet-shipping/voicelet-structure.html
// No production process, no user browser, no external packages.
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const PAGE = 'file:///D:/AAA/APP/Voicelet/docs/architecture/voicelet-shipping/voicelet-structure.html';
const OUT = path.join(ROOT, 'docs/evidence/2026-11-26-shipping-structure');
const PORT = 9456;
const PROFILE = path.join(ROOT, '_tmp/shipping-structure-cdp');

fs.mkdirSync(OUT, { recursive: true });
fs.mkdirSync(PROFILE, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function waitForEndpoint() {
  for (let i = 0; i < 80; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${PORT}/json/list`);
      if (r.ok) {
        const list = await r.json();
        const page = list.find((x) => x.type === 'page' && x.url.startsWith('file:'));
        if (page) return page;
      }
    } catch (_) {}
    await sleep(150);
  }
  throw new Error('Edge CDP endpoint not ready');
}

function connect(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    const pending = new Map();
    const events = [];
    let id = 0;
    ws.onopen = () => resolve({ ws, send, events });
    ws.onerror = (e) => reject(new Error('WebSocket error'));
    ws.onmessage = (ev) => {
      let msg;
      try { msg = JSON.parse(ev.data); } catch (_) { return; }
      if (msg.id && pending.has(msg.id)) {
        const { resolve: res, reject: rej } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) rej(new Error(JSON.stringify(msg.error)));
        else res(msg.result);
      } else if (msg.method) {
        events.push(msg);
      }
    };
    function send(method, params = {}) {
      return new Promise((res, rej) => {
        const mid = ++id;
        pending.set(mid, { resolve: res, reject: rej });
        ws.send(JSON.stringify({ id: mid, method, params }));
      });
    }
  });
}

async function main() {
  if (!fs.existsSync(EDGE)) throw new Error('Edge not found: ' + EDGE);
  const child = spawn(EDGE, [
    '--headless=new',
    '--disable-gpu',
    '--disable-extensions',
    '--no-first-run',
    '--no-default-browser-check',
    '--hide-scrollbars',
    '--force-device-scale-factor=1',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${PROFILE}`,
    '--window-size=1440,1200',
    PAGE
  ], { stdio: 'ignore', windowsHide: true });

  let cdp;
  try {
    const page = await waitForEndpoint();
    cdp = await connect(page.webSocketDebuggerUrl);
    const { send, events } = cdp;
    await send('Runtime.enable');
    await send('Page.enable');
    await send('Log.enable');

    async function evalJs(expression, awaitPromise = false) {
      const r = await send('Runtime.evaluate', {
        expression,
        returnByValue: true,
        awaitPromise,
        userGesture: true
      });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || 'JS exception');
      return r.result && r.result.value;
    }

    for (let i = 0; i < 60; i++) {
      const ready = await evalJs('document.readyState === "complete" && !!document.querySelector(".tab")');
      if (ready) break;
      await sleep(100);
    }

    const results = [];
    const errors = [];

    async function check(name, fn) {
      try {
        const value = await fn();
        results.push({ name, ok: true, value });
      } catch (e) {
        results.push({ name, ok: false, error: String(e && e.message || e) });
        errors.push(String(e && e.message || e));
      }
    }

    async function tab(name) {
      await evalJs(`document.querySelector('[data-tab="${name}"]').click()`);
      await sleep(380);
      return evalJs('document.querySelector(".panel:not([hidden])").id');
    }

    async function overflow() {
      return evalJs(`(() => {
        const vw = window.innerWidth;
        const bad = [];
        document.querySelectorAll('body *').forEach(el => {
          const cs = getComputedStyle(el);
          if (cs.display === 'none' || cs.visibility === 'hidden') return;
          const r = el.getBoundingClientRect();
          if (r.width > 1 && r.right > vw + 1) {
            bad.push({ tag: el.tagName.toLowerCase(), cls: String(el.className).slice(0, 70), right: Math.round(r.right), width: Math.round(r.width) });
          }
        });
        return { vw, docScroll: document.documentElement.scrollWidth, bodyScroll: document.body.scrollWidth, bad: bad.slice(0, 12) };
      })()`);
    }

    await check('initial panel = overview', async () => {
      const p = await evalJs('document.querySelector(".panel:not([hidden])").id');
      if (p !== 'panel-overview') throw new Error(p);
      return p;
    });
    await check('tabs switch', async () => {
      const out = {};
      for (const name of ['runtime', 'release', 'repo', 'gates', 'overview']) {
        out[name] = await tab(name);
      }
      if (out.runtime !== 'panel-runtime' || out.release !== 'panel-release' || out.repo !== 'panel-repo' || out.gates !== 'panel-gates' || out.overview !== 'panel-overview') {
        throw new Error(JSON.stringify(out));
      }
      return out;
    });
    await check('desktop no horizontal overflow', async () => {
      const o = await overflow();
      if (o.docScroll > o.vw + 1 || o.bodyScroll > o.vw + 1) throw new Error(JSON.stringify(o));
      return o;
    });
    await check('inspector opens and closes', async () => {
      await evalJs(`document.querySelector('[data-node="repo-src"]').click()`);
      await sleep(120);
      const open = await evalJs('({hidden: document.getElementById("inspector").hidden, title: document.getElementById("insTitle").textContent})');
      if (open.hidden || !open.title.includes('src/')) throw new Error(JSON.stringify(open));
      await evalJs('document.getElementById("insClose").click()');
      await sleep(80);
      const closed = await evalJs('document.getElementById("inspector").hidden');
      if (!closed) throw new Error('inspector did not close');
      return open;
    });
    await check('theme toggles', async () => {
      const before = await evalJs('document.documentElement.dataset.theme');
      await evalJs('document.getElementById("themeBtn").click()');
      const after = await evalJs('document.documentElement.dataset.theme');
      if (before === after) throw new Error('theme did not change');
      await evalJs('document.getElementById("themeBtn").click()');
      return { before, after };
    });
    await check('keyboard tabs and node activation', async () => {
      await tab('overview');
      const switched = await evalJs(`(() => {
        const t = document.querySelector('[data-tab="overview"]');
        t.focus();
        t.dispatchEvent(new KeyboardEvent('keydown', {key:'ArrowRight', bubbles:true}));
        return document.querySelector('.panel:not([hidden])').id;
      })()`);
      if (switched !== 'panel-runtime') throw new Error('arrow key did not switch: ' + switched);
      await tab('overview');
      const opened = await evalJs(`(() => {
        const n = document.querySelector('[data-node="repo-src"]');
        n.focus();
        n.dispatchEvent(new KeyboardEvent('keydown', {key:'Enter', bubbles:true}));
        return { hidden: document.getElementById('inspector').hidden, title: document.getElementById('insTitle').textContent };
      })()`);
      if (opened.hidden || !opened.title.includes('src/')) throw new Error(JSON.stringify(opened));
      await evalJs('document.dispatchEvent(new KeyboardEvent("keydown", {key:"Escape", bubbles:true}))');
      const closed = await evalJs('document.getElementById("inspector").hidden');
      if (!closed) throw new Error('Escape did not close inspector');
      return { switched, opened, closed };
    });
    await check('760px no horizontal overflow', async () => {
      await send('Emulation.setDeviceMetricsOverride', { width: 760, height: 1900, deviceScaleFactor: 1, mobile: false });
      await sleep(250);
      const out = {};
      for (const name of ['overview', 'runtime', 'release', 'repo', 'gates']) {
        await tab(name);
        const o = await overflow();
        out[name] = o;
        if (o.docScroll > o.vw + 1 || o.bodyScroll > o.vw + 1) throw new Error(name + ':' + JSON.stringify(o));
      }
      out.tabs = await evalJs('Array.from(document.querySelectorAll(".tab")).map(t => ({text:t.textContent, left:Math.round(t.getBoundingClientRect().left), right:Math.round(t.getBoundingClientRect().right), width:Math.round(t.getBoundingClientRect().width)}))');
      out.tabsBox = await evalJs('(() => { const e=document.querySelector(".tabs"); const r=e.getBoundingClientRect(); return {left:Math.round(r.left), right:Math.round(r.right), clientWidth:e.clientWidth, scrollWidth:e.scrollWidth}; })()');
      return out;
    });
    await check('520px no horizontal overflow', async () => {
      await send('Emulation.setDeviceMetricsOverride', { width: 520, height: 1800, deviceScaleFactor: 1, mobile: false });
      await sleep(250);
      const out = {};
      for (const name of ['overview', 'runtime', 'release', 'repo', 'gates']) {
        await tab(name);
        const o = await overflow();
        out[name] = o;
        if (o.docScroll > o.vw + 1 || o.bodyScroll > o.vw + 1) throw new Error(name + ':' + JSON.stringify(o));
      }
      return out;
    });
    await check('no page console errors', async () => {
      const pageErrors = events.filter((e) => {
        if (e.method === 'Runtime.exceptionThrown') return true;
        if (e.method === 'Log.entryAdded' && e.params && e.params.entry && e.params.entry.level === 'error') {
          const t = e.params.entry.text || '';
          return !/LoadEnclaveImageW|external_registry_loader|QQBrowser|fallback_task_provider/.test(t);
        }
        return false;
      });
      if (pageErrors.length) throw new Error(JSON.stringify(pageErrors.slice(0, 3)));
      return 0;
    });

    // Restore desktop viewport and capture an inspector screenshot as interaction proof.
    await send('Emulation.setDeviceMetricsOverride', { width: 1440, height: 1100, deviceScaleFactor: 1, mobile: false });
    await sleep(200);
    await tab('runtime');
    await evalJs(`document.querySelector('[data-node="offline-asr"]').click()`);
    await sleep(200);
    const shot = await send('Page.captureScreenshot', { format: 'png', fromSurface: true });
    fs.writeFileSync(path.join(OUT, 'runtime-inspector.png'), Buffer.from(shot.data, 'base64'));

    const report = {
      generatedAt: new Date().toISOString(),
      page: PAGE,
      viewport: '1440x1200',
      checks: results,
      consoleErrors: events.filter((e) => e.method === 'Runtime.exceptionThrown').length,
      failed: results.filter((x) => !x.ok).length
    };
    fs.writeFileSync(path.join(OUT, 'verify.json'), JSON.stringify(report, null, 2));
    console.log(JSON.stringify(report, null, 2));

    cdp.ws.close();
    if (errors.length) process.exitCode = 1;
  } finally {
    try { child.kill(); } catch (_) {}
    await sleep(250);
  }
}

main().catch((e) => {
  console.error('CHECK_FAILED', e && e.stack || e);
  process.exit(2);
});
