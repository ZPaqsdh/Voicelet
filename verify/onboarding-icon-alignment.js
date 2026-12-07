// Headless Edge icon/text alignment audit for the onboarding prototype.
// No production app, no real audio/model/network.
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const PAGE = 'file:///D:/AAA/APP/Voicelet/prototype-html/onboarding-v1.html';
const OUT = path.join(ROOT, 'docs/evidence/2026-11-27-onboarding-prototype/icon-alignment');
const PORT = 9460;
const PROFILE = path.join(ROOT, '_tmp/onboarding-icon-alignment-cdp');
const FIXTURE_ROOT = path.join(ROOT, '_tmp/onboarding-model-fixture');
const FIXTURE_MODEL = path.join(FIXTURE_ROOT, 'sherpa-onnx-sense-voice-test');

fs.mkdirSync(OUT, { recursive: true });
fs.mkdirSync(PROFILE, { recursive: true });
fs.mkdirSync(FIXTURE_MODEL, { recursive: true });
fs.writeFileSync(path.join(FIXTURE_MODEL, 'model.int8.onnx'), '');
fs.writeFileSync(path.join(FIXTURE_MODEL, 'tokens.txt'), '');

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
    ws.onerror = () => reject(new Error('WebSocket error'));
    ws.onmessage = (ev) => {
      let msg;
      try { msg = JSON.parse(ev.data); } catch (_) { return; }
      if (msg.id && pending.has(msg.id)) {
        const { resolve: res, reject: rej } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) rej(new Error(JSON.stringify(msg.error)));
        else res(msg.result);
      } else if (msg.method) events.push(msg);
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

const MEASURE_FN = `
(() => {
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d');
  function visible(el) { if (!el) return false; const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && el.getClientRects().length > 0; }
  function rect(el) { if (!visible(el)) return null; const r = el.getBoundingClientRect(); return {top:r.top,bottom:r.bottom,left:r.left,right:r.right,width:r.width,height:r.height,cx:r.left+r.width/2,cy:r.top+r.height/2}; }
  function textInfo(el) {
    if (!el || !visible(el)) return null;
    const cs = getComputedStyle(el);
    const direct = Array.from(el.childNodes).filter(n => n.nodeType === 3 && n.textContent.trim());
    let range = document.createRange();
    if (direct.length) {
      range.setStart(direct[0], 0);
      range.setEnd(direct[direct.length - 1], direct[direct.length - 1].textContent.length);
    } else {
      range.selectNodeContents(el);
    }
    const rects = Array.from(range.getClientRects()).filter(r => r.width > 1 && r.height > 1);
    if (!rects.length) return null;
    const r = rects[0];
    ctx.font = cs.font || (cs.fontStyle + ' ' + cs.fontWeight + ' ' + cs.fontSize + ' ' + cs.fontFamily);
    const text = direct.length ? direct.map(n => n.textContent).join('').trim() : el.textContent.trim();
    const m = ctx.measureText(text);
    const fa = m.fontBoundingBoxAscent || m.actualBoundingBoxAscent || parseFloat(cs.fontSize) * .8;
    const fd = m.fontBoundingBoxDescent || m.actualBoundingBoxDescent || parseFloat(cs.fontSize) * .2;
    const aa = m.actualBoundingBoxAscent || fa;
    const ad = m.actualBoundingBoxDescent || fd;
    const baseline = r.top + (r.height - (fa + fd)) / 2 + fa;
    const ink = baseline - (aa - ad) / 2;
    return {top:r.top,bottom:r.bottom,cx:r.left+r.width/2,cy:r.top+r.height/2,ink,lineHeight:parseFloat(cs.lineHeight)||r.height,text};
  }
  function pairInk(name, iconSel, textSel, tol) {
    return pairNodesInk(name, document.querySelector(iconSel), document.querySelector(textSel), tol);
  }
  function pairNodesInk(name, iconEl, textEl, tol) {
    const icon = rect(iconEl);
    const text = textInfo(textEl);
    if (!icon || !text) return {name, skipped:true};
    const delta = icon.cy - text.ink;
    return {name, kind:'ink', iconY:icon.cy, textInkY:text.ink, delta, tol: tol || .75, ok: Math.abs(delta) <= (tol || .75)};
  }
  function pairBlock(name, iconSel, blockSel, tol) {
    const icon = rect(document.querySelector(iconSel));
    const block = rect(document.querySelector(blockSel));
    if (!icon || !block) return {name, skipped:true};
    const delta = icon.cy - block.cy;
    return {name, kind:'block', iconY:icon.cy, blockY:block.cy, delta, tol: tol || 2, ok: Math.abs(delta) <= (tol || 2)};
  }
  return {
    header: pairInk('header logo / Voicelet', '.titlebar .logo', '.titlebar .nm', .75),
    privacy: Array.from(document.querySelectorAll('.privacy .p')).map((p,i) => pairNodesInk('privacy ' + (i+1), p.querySelector('.ic'), p.querySelector('b'), .75)),
    env: Array.from(document.querySelectorAll('.env-row')).map((row,i) => pairNodesInk('env ' + (i+1), row.querySelector('.dot-ok'), row.querySelector('.name'), .75)),
    callout: pairInk('callout alert / first line', '.callout .ic', '.callout b', .75),
    flow: Array.from(document.querySelectorAll('.flow .fn')).map((f,i) => pairNodesInk('flow ' + (i+1), f.querySelector('.fi .ic'), f.querySelector('b'), .75)),
    checklines: Array.from(document.querySelectorAll('.checkline')).filter(c => c.id && c.querySelector('.ic')).map((c) => pairNodesInk('checkline ' + c.id, c.querySelector('.ic'), c, .75)),
    modelBlock: pairBlock('model tile / text block', '.model-card .model-ic', '.model-card > div', 2),
    localBlock: pairBlock('local tile / text block', '.local-item .model-ic.small', '.local-item .li-main', 2),
    folderBtn: pairInk('folder button', '#pickModelFolder .ic', '#pickModelFolder', .75),
    downloadBtn: pairInk('download button', '#modelDownload .ic', '#modelDownloadLabel', .75),
    testBtn: pairInk('test button', '#startTest .ic', '#startTestLabel', .75),
    testStatus: (() => { const st=document.querySelector('.test-status'); const dot=st.querySelector('.rec-dot,.spinner'); if(!dot) return {name:'test status',ok:true,skipped:true}; return pairInk('test status dot / text', '.test-status .rec-dot', '.test-status', .75); })(),
    stepDone: pairInk('done step check / label', '.step.done .num', '.step.done', .75),
    doneTip: (() => { const tip=document.querySelector('.done-tip'); if(!tip) return {name:'done tip',ok:true,skipped:true}; return pairBlock('done tip marker / text block', '.done-tip .n', '.done-tip > div', 2); })()
  };
})()
`;

async function main() {
  if (!fs.existsSync(EDGE)) throw new Error('Edge not found: ' + EDGE);
  const child = spawn(EDGE, [
    '--headless=new', '--disable-gpu', '--disable-extensions', '--no-first-run',
    '--no-default-browser-check', '--hide-scrollbars', '--force-device-scale-factor=1',
    `--remote-debugging-port=${PORT}`, `--user-data-dir=${PROFILE}`,
    '--window-size=1440,1000', PAGE
  ], { stdio: 'ignore', windowsHide: true });

  let cdp;
  try {
    const page = await waitForEndpoint();
    cdp = await connect(page.webSocketDebuggerUrl);
    const { send, events } = cdp;
    await send('Runtime.enable');
    await send('Page.enable');

    async function evalJs(expression) {
      const r = await send('Runtime.evaluate', { expression, returnByValue: true, userGesture: true });
      if (r.exceptionDetails) {
        throw new Error((r.exceptionDetails.exception && r.exceptionDetails.exception.description) || r.exceptionDetails.text || 'JS exception');
      }
      return r.result && r.result.value;
    }
    async function waitReady() {
      for (let i = 0; i < 80; i++) {
        if (await evalJs('document.readyState === "complete" && !!document.querySelector("#nextBtn")')) return;
        await sleep(100);
      }
      throw new Error('page not ready');
    }
    async function click(sel) {
      await evalJs(`(() => { const e=document.querySelector(${JSON.stringify(sel)}); if(!e)throw new Error('missing ${sel}'); e.click(); return true; })()`);
      await sleep(180);
    }
    async function pickFixture() {
      await send('DOM.enable');
      const doc = await send('DOM.getDocument');
      const node = await send('DOM.querySelector', { nodeId: doc.root.nodeId, selector: '#modelFolderInput' });
      await send('DOM.setFileInputFiles', { nodeId: node.nodeId, files: [FIXTURE_ROOT] });
      await sleep(450);
    }
    async function measure() { return evalJs(MEASURE_FN); }
    function flatten(obj) {
      const out = [];
      const push = (x) => { if (!x) return; if (Array.isArray(x)) x.forEach(push); else out.push(x); };
      Object.values(obj).forEach(push);
      return out;
    }
    async function collect(label, extra) {
      const raw = await measure();
      const pairs = flatten(raw).filter(x => x && x.name && !x.skipped);
      return { label, pairs, extra: extra || null };
    }

    await waitReady();
    const results = [];
    results.push(await collect('welcome', { step: 'welcome' }));

    await click('#nextBtn');
    await sleep(250);
    await click('#sayallDetect');
    await sleep(1100);
    results.push(await collect('mic-ready', { step: 'mic' }));

    await click('#nextBtn');
    await sleep(250);
    results.push(await collect('model-idle', { step: 'model' }));
    await pickFixture();
    results.push(await collect('model-local', { step: 'model-local' }));
    await click('#clearLocal');
    await sleep(150);
    results.push(await collect('model-download', { step: 'model-download' }));
    await pickFixture();
    await click('#nextBtn');
    await sleep(250);
    results.push(await collect('test-idle', { step: 'test' }));
    await click('#startTest');
    await sleep(3400);
    results.push(await collect('test-success', { step: 'test-success' }));
    await click('#nextBtn');
    await sleep(300);
    results.push(await collect('done', { step: 'done' }));

    const all = [];
    results.forEach(r => r.pairs.forEach(p => all.push({...p, page:r.label})));
    const failed = all.filter(p => !p.ok);
    const report = {
      generatedAt: new Date().toISOString(),
      page: PAGE,
      toleranceInk: 0.75,
      toleranceBlock: 2,
      pageResults: results,
      total: all.length,
      failed: failed.length,
      failures: failed,
      consoleErrors: events.filter(e => e.method === 'Runtime.exceptionThrown').length
    };
    fs.writeFileSync(path.join(OUT, 'icon-alignment.json'), JSON.stringify(report, null, 2));
    console.log(JSON.stringify({ total: report.total, failed: report.failed, failures: report.failures, consoleErrors: report.consoleErrors }, null, 2));
    cdp.ws.close();
    if (report.failed) process.exitCode = 1;
  } finally {
    try { child.kill(); } catch (_) {}
    await sleep(250);
  }
}

main().catch((e) => {
  console.error('CHECK_FAILED', e && e.stack || e);
  process.exit(2);
});
