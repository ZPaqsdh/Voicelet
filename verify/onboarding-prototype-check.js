// Headless Edge check for prototype-html/onboarding-v1.html
// No production app, no real audio/model/network.
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const PAGE = 'file:///D:/AAA/APP/Voicelet/prototype-html/onboarding-v1.html';
const OUT = path.join(ROOT, 'docs/evidence/2026-11-27-onboarding-prototype');
const PORT = 9457;
const PROFILE = path.join(ROOT, '_tmp/onboarding-prototype-cdp');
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
    await send('Log.enable');

    async function evalJs(expression, awaitPromise = false) {
      const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise, userGesture: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || 'JS exception');
      return r.result && r.result.value;
    }
    async function waitReady() {
      for (let i = 0; i < 80; i++) {
        if (await evalJs('document.readyState === "complete" && !!document.querySelector("#nextBtn")')) return;
        await sleep(100);
      }
      throw new Error('page not ready');
    }
    async function shot(name) {
      await evalJs(`(() => { const t=document.querySelector('#toast'); if(t){ t.className='toast'; t.textContent=''; } return true; })()`);
      await sleep(220);
      const s = await send('Page.captureScreenshot', { format: 'png', fromSurface: true });
      fs.writeFileSync(path.join(OUT, name + '.png'), Buffer.from(s.data, 'base64'));
    }
    async function click(sel) {
      await evalJs(`(() => { const e = document.querySelector(${JSON.stringify(sel)}); if(!e) throw new Error('missing ${sel}'); e.click(); return true; })()`);
    }
    async function stateText() {
      return evalJs(`(() => ({
        step: (document.querySelector('.step.active')||{}).textContent || '',
        nextDisabled: !!document.querySelector('#nextBtn').disabled,
        nextText: (document.querySelector('#nextBtn')||{}).textContent || '',
        done: !document.querySelector('#doneView').hidden,
        wizardHidden: document.querySelector('#wizard').hidden,
        theme: document.documentElement.dataset.theme
      }))()`);
    }
    async function overflow() {
      return evalJs(`(() => {
        const vw = window.innerWidth;
        const bad = [];
        document.querySelectorAll('body *').forEach(el => {
          const cs = getComputedStyle(el);
          if (cs.display === 'none' || cs.visibility === 'hidden') return;
          const r = el.getBoundingClientRect();
          if (r.width > 1 && r.right > vw + 1) bad.push({tag:el.tagName.toLowerCase(),cls:String(el.className).slice(0,60),right:Math.round(r.right),width:Math.round(r.width)});
        });
        return {vw, doc:document.documentElement.scrollWidth, body:document.body.scrollWidth, bad:bad.slice(0,10)};
      })()`);
    }

    const report = { generatedAt: new Date().toISOString(), page: PAGE, checks: [], consoleErrors: 0, failed: 0 };
    async function check(name, fn) {
      try {
        const value = await fn();
        report.checks.push({ name, ok: true, value });
      } catch (e) {
        report.checks.push({ name, ok: false, error: String(e && e.message || e) });
        report.failed++;
      }
    }

    await waitReady();
    await shot('01-welcome-light');
    await check('welcome initial gate', async () => {
      const s = await stateText();
      if (s.step.trim() !== '1欢迎' && !/1\s*欢迎/.test(s.step)) throw new Error(JSON.stringify(s));
      if (s.nextDisabled) throw new Error('next should be enabled initially');
      return s;
    });
    await check('environment blocker gate', async () => {
      await click('#envToggle');
      const blocked = await stateText();
      if (!blocked.nextDisabled) throw new Error('next should be disabled when WebView2 missing');
      await shot('02-welcome-blocked');
      await click('#envToggle');
      const restored = await stateText();
      if (restored.nextDisabled) throw new Error('next should restore after env fix');
      await sleep(2800);
      return { blocked, restored };
    });
    await check('theme toggle', async () => {
      await click('#themeBtn');
      const dark = await stateText();
      if (dark.theme !== 'dark') throw new Error('theme did not switch to dark');
      await sleep(2800);
      await shot('03-welcome-dark');
      await click('#themeBtn');
      return dark;
    });

    await click('#nextBtn');
    await sleep(220);
    await check('mic initial gate', async () => {
      const s = await stateText();
      if (!s.nextDisabled) throw new Error('next should be disabled before mic detect');
      return s;
    });
    await shot('04-mic-sayall');
    await check('sayall failure gate', async () => {
      await evalJs('document.querySelector("#sayallFail").checked = true; document.querySelector("#sayallFail").dispatchEvent(new Event("change", {bubbles:true}));');
      const blocked = await stateText();
      if (!blocked.nextDisabled) throw new Error('next should be disabled when SayAll is unavailable');
      const err = await evalJs('!document.querySelector("#sayallError").hidden');
      if (!err) throw new Error('SayAll failure reason should be visible');
      await evalJs('document.querySelector("#sayallFail").checked = false; document.querySelector("#sayallFail").dispatchEvent(new Event("change", {bubbles:true}));');
      return { blocked, err };
    });
    await click('#sayallDetect');
    await sleep(1150);
    await check('sayall detect gate', async () => {
      const s = await stateText();
      if (s.nextDisabled) throw new Error('next should be enabled after SayAll detect');
      const p = await evalJs('document.querySelector("#sayallResult").textContent');
      if (!/已就绪/.test(p)) throw new Error('sayall result not ready: ' + p);
      const wave = await evalJs(`(() => { const l=document.querySelector('#sayallLevel'); if(!l.classList.contains('on')) return null; const bars=[].slice.call(l.children).map(i=>getComputedStyle(i).backgroundColor); return { unique:[...new Set(bars)], count:bars.length }; })()`);
      if (!wave || wave.unique.length !== 1) throw new Error('waveform should be one color: ' + JSON.stringify(wave));
      const rgb = (wave.unique[0].match(/\d+/g) || []).map(Number);
      if (!(rgb[0] > rgb[1] + 30 && rgb[0] > rgb[2] + 30)) throw new Error('waveform should be red: ' + wave.unique[0]);
      const jargon = await evalJs('document.body.innerText.includes("电平")');
      if (jargon) throw new Error('jargon "电平" still present');
      return { state: s, result: p, wave: wave.unique[0] };
    });
    await shot('05-mic-sayall-ready');
    await check('system mic path', async () => {
      await evalJs(`document.querySelector('[data-micpath="system"]').click()`);
      await sleep(160);
      const before = await stateText();
      if (!before.nextDisabled) throw new Error('switching path should reset gate');
      await click('#sysDetect');
      await sleep(1150);
      const after = await stateText();
      if (after.nextDisabled) throw new Error('system mic should pass after detect');
      await sleep(2800);
      return { before, after };
    });
    await shot('06-mic-system-ready');
    await sleep(300);

    await click('#nextBtn');
    await sleep(220);
    await check('model initial gate', async () => {
      const s = await stateText();
      if (!s.nextDisabled) throw new Error('model next should be disabled initially');
      const layout = await evalJs(`(() => {
        const block=document.querySelector('#downloadBlock');
        const btn=document.querySelector('#modelDownload');
        const br=block.getBoundingClientRect(), tr=btn.getBoundingClientRect();
        return {
          supportTable: !!document.querySelector('.support-card'),
          blockHidden: block.hidden,
          blockVisible: !block.hidden && br.top < innerHeight && br.bottom > 0,
          btnVisible: !btn.hidden && tr.top >= 0 && tr.bottom <= innerHeight,
          vh: innerHeight, blockBottom: Math.round(br.bottom), btnBottom: Math.round(tr.bottom)
        };
      })()`);
      if (layout.supportTable) throw new Error('support table should be removed');
      if (!layout.blockVisible) throw new Error('download block not visible on first screen: ' + JSON.stringify(layout));
      if (!layout.btnVisible) throw new Error('download button not operable on first screen: ' + JSON.stringify(layout));
      return { state: s, layout };
    });
    await shot('07-model-idle');
    await check('local model selection gate', async () => {
      const input = await evalJs('!!document.querySelector("#modelFolderInput") && document.querySelector("#modelFolderInput").hasAttribute("webkitdirectory")');
      if (!input) throw new Error('folder picker input missing');
      await send('DOM.enable');
      const doc = await send('DOM.getDocument');
      const node = await send('DOM.querySelector', { nodeId: doc.root.nodeId, selector: '#modelFolderInput' });
      await send('DOM.setFileInputFiles', { nodeId: node.nodeId, files: [FIXTURE_ROOT] });
      await sleep(500);
      const selected = await stateText();
      if (selected.nextDisabled) throw new Error('next should be enabled after local model selection');
      const localVisible = await evalJs('!document.querySelector("#localList").hidden');
      const downloadHidden = await evalJs('document.querySelector("#downloadBlock").hidden');
      const detected = await evalJs('document.querySelector("#localList").innerText');
      if (!localVisible || !downloadHidden || !/SenseVoice/.test(detected)) throw new Error('local model not detected: ' + detected);
      await shot('07b-model-local');
      await click('#clearLocal');
      await sleep(160);
      const cleared = await stateText();
      if (!cleared.nextDisabled) throw new Error('clearing local model should disable next');
      const downloadVisible = await evalJs('!document.querySelector("#downloadBlock").hidden');
      if (!downloadVisible) throw new Error('download block did not return after clear');
      return { selected, cleared, detected };
    });
    await click('#modelDownload');
    await sleep(650);
    await shot('08-model-downloading');
    await sleep(3600);
    await check('model download gate', async () => {
      const s = await stateText();
      if (s.nextDisabled) throw new Error('model next should be enabled after simulated download');
      const badge = await evalJs('document.querySelector("#modelBadge").textContent');
      if (badge !== '已就绪') throw new Error('model badge not ready: ' + badge);
      return { state: s, badge };
    });
    await shot('09-model-ready');
    await check('model failure and retry', async () => {
      await click('#modelFail');
      await sleep(220);
      const failed = await stateText();
      if (!failed.nextDisabled) throw new Error('next should be disabled on model failure');
      const err = await evalJs('!document.querySelector("#modelError").hidden');
      if (!err) throw new Error('model failure reason should be visible');
      await shot('09b-model-error');
      await click('#modelRetry');
      await sleep(3900);
      const retried = await stateText();
      if (retried.nextDisabled) throw new Error('next should be enabled after retry');
      const badge = await evalJs('document.querySelector("#modelBadge").textContent');
      if (badge !== '已就绪') throw new Error('model retry not ready: ' + badge);
      await shot('09c-model-retry-ready');
      return { failed, retried, badge };
    });

    await click('#nextBtn');
    await sleep(220);
    await check('hotkey demo change', async () => {
      await click('#changeKey');
      const open = await evalJs('!document.querySelector("#keyModal").hidden');
      if (!open) throw new Error('key modal did not open');
      await evalJs('document.querySelector("#keyOpts [data-key=\\"右 Ctrl\\"]").click()');
      await sleep(160);
      const cap = await evalJs('document.querySelector("#hotkeyCap").textContent');
      if (cap !== '右 Ctrl') throw new Error('hotkey cap not updated: ' + cap);
      const closed = await evalJs('document.querySelector("#keyModal").hidden');
      if (!closed) throw new Error('key modal did not close');
      return cap;
    });
    await check('test failure gate', async () => {
      const before = await stateText();
      if (!before.nextDisabled) throw new Error('test next should be disabled initially');
      await evalJs('document.querySelector("#failOutput").checked = true; document.querySelector("#failOutput").dispatchEvent(new Event("change", {bubbles:true}));');
      await click('#startTest');
      await sleep(3000);
      const after = await stateText();
      if (!after.nextDisabled) throw new Error('test next should stay disabled on output failure');
      const out = await evalJs('document.querySelector("#testOut").value');
      if (out.trim()) throw new Error('failure scenario should not write textarea');
      const recognized = await evalJs('!document.querySelector("#recognizedOnly").hidden');
      if (!recognized) throw new Error('failure scenario should show recognition result');
      return { before, after, textarea: out };
    });
    await shot('10-test-fail');
    await check('test success gate', async () => {
      await evalJs('document.querySelector("#failOutput").checked = false; document.querySelector("#failOutput").dispatchEvent(new Event("change", {bubbles:true}));');
      await click('#startTest');
      await sleep(3200);
      const after = await stateText();
      if (after.nextDisabled) throw new Error('test next should enable after real test text');
      const out = await evalJs('document.querySelector("#testOut").value');
      if (!out.trim()) throw new Error('test textarea is empty');
      const check = await evalJs('document.querySelector("#testCheck").textContent');
      if (check !== '已通过') throw new Error('test check not passed: ' + check);
      return { after, textarea: out, check };
    });
    await shot('11-test-success');
    await click('#nextBtn');
    await sleep(250);
    await check('done view', async () => {
      const s = await stateText();
      if (!s.done || !s.wizardHidden) throw new Error(JSON.stringify(s));
      return s;
    });
    await shot('12-done');

    // Responsive checks from a fresh page
    await send('Page.navigate', { url: PAGE });
    await waitReady();
    await check('760 no overflow', async () => {
      await send('Emulation.setDeviceMetricsOverride', { width: 760, height: 1350, deviceScaleFactor: 1, mobile: false });
      await sleep(300);
      const o = await overflow();
      if (o.doc > o.vw + 1 || o.body > o.vw + 1) throw new Error(JSON.stringify(o));
      return o;
    });
    await shot('13-welcome-760');
    await check('520 no overflow', async () => {
      await send('Emulation.setDeviceMetricsOverride', { width: 520, height: 1550, deviceScaleFactor: 1, mobile: false });
      await sleep(300);
      const o = await overflow();
      if (o.doc > o.vw + 1 || o.body > o.vw + 1) throw new Error(JSON.stringify(o));
      return o;
    });
    await shot('14-welcome-520');

    await check('no page console errors', async () => {
      const errs = events.filter((e) => {
        if (e.method === 'Runtime.exceptionThrown') return true;
        if (e.method === 'Log.entryAdded' && e.params && e.params.entry && e.params.entry.level === 'error') {
          return !/LoadEnclaveImageW|external_registry_loader|QQBrowser|fallback_task_provider/.test(e.params.entry.text || '');
        }
        return false;
      });
      if (errs.length) throw new Error(JSON.stringify(errs.slice(0, 3)));
      return 0;
    });
    report.consoleErrors = events.filter((e) => e.method === 'Runtime.exceptionThrown').length;
    fs.writeFileSync(path.join(OUT, 'verify.json'), JSON.stringify(report, null, 2));
    console.log(JSON.stringify(report, null, 2));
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
