// Real-app onboarding UI gate check (CDP, no real mic/output).
// Stages a throwaway root; never touches app/config.json or models.
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const EXE = path.join(ROOT, 'target/release/voicelet.exe');
const STAGE = path.join(ROOT, '_tmp/onboarding-prod-check');
const OUT = path.join(ROOT, 'docs/evidence/2026-11-27-onboarding-v1');
const PORT = 9341;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const checks = [];
let consoleErrors = 0;

function rm(p) { try { fs.rmSync(p, { recursive: true, force: true }); } catch (_) {} }
function mkdir(p) { fs.mkdirSync(p, { recursive: true }); }

function prep() {
  if (!fs.existsSync(EXE)) throw new Error('missing release exe: ' + EXE);
  rm(STAGE);
  mkdir(STAGE);
  mkdir(path.join(STAGE, 'data'));
  fs.cpSync(path.join(ROOT, 'app/ui'), path.join(STAGE, 'ui'), { recursive: true });
  fs.copyFileSync(path.join(ROOT, 'app/WebView2Loader.dll'), path.join(STAGE, 'WebView2Loader.dll'));
  fs.symlinkSync(path.join(ROOT, 'app/runtime'), path.join(STAGE, 'runtime'), 'junction');
  fs.symlinkSync(path.join(ROOT, 'models'), path.join(STAGE, 'models'), 'junction');
  const cfg = JSON.parse(fs.readFileSync(path.join(ROOT, 'app/config.json'), 'utf8'));
  cfg.onboarded = false;
  cfg.settings.desktop_preview = false;
  cfg.settings.desktop_bar = true;
  cfg.settings.out = 'type';
  cfg.settings.dev = 'cable';
  fs.writeFileSync(path.join(STAGE, 'config.json'), JSON.stringify(cfg, null, 2));
  mkdir(OUT);
}

async function waitEndpoint() {
  for (let i = 0; i < 100; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      const page = list.find((x) => x.type === 'page' && x.title === 'Voicelet');
      if (page) return page;
    } catch (_) {}
    await sleep(150);
  }
  throw new Error('CDP target not ready');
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
        const { res, rej } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) rej(new Error(JSON.stringify(msg.error)));
        else res(msg.result);
      } else if (msg.method) events.push(msg);
    };
    function send(method, params = {}) {
      return new Promise((res, rej) => {
        const mid = ++id;
        pending.set(mid, { res, rej });
        ws.send(JSON.stringify({ id: mid, method, params }));
      });
    }
  });
}

async function main() {
  prep();
  const child = spawn(EXE, ['--no-tray'], {
    cwd: STAGE,
    windowsHide: true,
    env: {
      ...process.env,
      VOICELET_ROOT: STAGE,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`
    }
  });
  let cdp;
  try {
    const page = await waitEndpoint();
    cdp = await connect(page.webSocketDebuggerUrl);
    const { send, events } = cdp;
    await send('Runtime.enable');
    await send('Page.enable');
    await send('Log.enable');
    const ev = async (expr) => {
      const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true, userGesture: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || 'JS exception');
      return r.result ? r.result.value : null;
    };
    const click = async (sel) => {
      await ev(`(() => { const e=document.querySelector(${JSON.stringify(sel)}); if(!e)throw new Error('missing ${sel}'); e.click(); return true; })()`);
      await sleep(180);
    };
    const shot = async (name) => {
      const s = await send('Page.captureScreenshot', { format: 'png', fromSurface: true });
      fs.writeFileSync(path.join(OUT, name + '.png'), Buffer.from(s.data, 'base64'));
    };
    const check = async (name, fn) => {
      try { checks.push({ name, ok: true, value: await fn() }); }
      catch (e) { checks.push({ name, ok: false, error: String(e && e.message || e) }); }
    };
    for (let i = 0; i < 80; i++) {
      if (await ev('document.readyState === "complete" && !!document.querySelector("#onboard") && !!window.PF')) break;
      await sleep(100);
    }
    await check('welcome open / no skip', async () => {
      const s = await ev(`(() => ({
        open: !document.querySelector('#onboard').classList.contains('hidden'),
        skip: !!document.querySelector('#ob-skip'),
        steps: document.querySelectorAll('#obProgress .ob2-step').length,
        body: document.querySelector('#obbody').innerText,
        nextDisabled: document.querySelector('#ob-next').disabled,
        pf: window.PF && { ok: window.PF.ok, root: window.PF.root, webview2: window.PF.webview2 }
      }))()`);
      if (!s.open || s.skip || s.steps !== 4) throw new Error(JSON.stringify(s));
      if (s.nextDisabled || !s.pf || !s.pf.ok) throw new Error(JSON.stringify(s));
      if (!/欢迎使用 Voicelet/.test(s.body) || !/程序目录完整/.test(s.body)) throw new Error('welcome body incomplete');
      return s;
    });
    await shot('01-welcome');

    await click('#ob-next');
    await check('mic page gates', async () => {
      const s = await ev(`(() => ({
        body: document.querySelector('#obbody').innerText,
        segs: document.querySelectorAll('#obbody .ob2-src-card').length,
        nextDisabled: document.querySelector('#ob-next').disabled
      }))()`);
      if (!/连接麦克风/.test(s.body) || s.segs !== 2 || !s.nextDisabled) throw new Error(JSON.stringify(s));
      await ev('window.__micProbe({ok:true,peak:0.55,err:""})');
      await sleep(200);
      const after = await ev('({ disabled: document.querySelector("#ob-next").disabled, gate: document.querySelector("#obGate").textContent })');
      if (after.disabled || !/麦克风检测通过/.test(after.gate)) throw new Error(JSON.stringify(after));
      return { before: s, after };
    });
    await shot('02-mic');

    await click('#ob-next');
    await check('model page no table / download visible', async () => {
      const s = await ev(`(() => ({
        body: document.querySelector('#obbody').innerText,
        supportTable: !!document.querySelector('#obbody .support-card'),
        download: !!document.querySelector('#obDownloadGroup'),
        nextDisabled: document.querySelector('#ob-next').disabled
      }))()`);
      if (s.supportTable || !s.download || !/支持 SenseVoice/.test(s.body)) throw new Error(JSON.stringify(s));
      if (s.nextDisabled) throw new Error('model gate should be ready');
      await ev('OB.localModel={ok:true,engine:"sensevoice",dir:"D:\\\\fixture\\\\sense-voice"};obRender()');
      await sleep(120);
      const local = await ev('({ body: document.querySelector("#obbody").innerText, download: !!document.querySelector("#obDownloadGroup") })');
      if (!/已使用/.test(local.body)) throw new Error('local model not shown: ' + local.body.slice(0, 200));
      if (local.download) throw new Error('download should hide when local selected');
      await ev('OB.localModel=null;S.settings.mdir="";S.settings.engine="sensevoice";save();obRender()');
      await sleep(120);
      return { s, local };
    });
    await shot('03-model');

    await check('hotkey reserved rejection', async () => {
      const s = await ev('({ altTab: validateHotkey("Tab",["左Alt"]).block, win: validateHotkey("KeyA",["Win"]).block, esc: validateHotkey("Escape",[]).block, rightAlt: validateHotkey(null,["右Alt"]).block || "", letter: validateHotkey("KeyA",[]).warn })');
      if (!s.altTab || !s.win || !s.esc || s.rightAlt || !s.letter) throw new Error(JSON.stringify(s));
      return s;
    });

    await click('#ob-next');
    await check('test fail gate', async () => {
      await click('#obTestStart');
      await ev('document.querySelector("#obTestOut").value=""; window.__realResult({text:"你好"},{mode:"typed",chars:0})');
      await sleep(150);
      const s = await ev('({ passed: OB.testPassed, disabled: document.querySelector("#ob-next").disabled, msg: OB.testMsg })');
      if (s.passed || !s.disabled) throw new Error(JSON.stringify(s));
      return s;
    });
    await check('test pass gate', async () => {
      await click('#obTestStart');
      await ev('document.querySelector("#obTestOut").value="你好，世界"; window.__realResult({text:"你好，世界"},{mode:"typed",chars:5})');
      await sleep(150);
      const s = await ev('({ passed: OB.testPassed, disabled: document.querySelector("#ob-next").disabled, msg: OB.testMsg, out: document.querySelector("#obTestOut").value })');
      if (!s.passed || s.disabled) throw new Error(JSON.stringify(s));
      return s;
    });
    await shot('04-test-pass');

    await click('#ob-next');
    await sleep(500);
    await check('complete writes onboarded', async () => {
      const s = await ev('({ onboarded: S.onboarded, hidden: document.querySelector("#onboard").classList.contains("hidden"), appHidden: document.querySelector("#app").classList.contains("hidden") })');
      const cfg = JSON.parse(fs.readFileSync(path.join(STAGE, 'config.json'), 'utf8'));
      if (!s.onboarded || !s.hidden || s.appHidden || !cfg.onboarded) throw new Error(JSON.stringify({ s, cfg: cfg.onboarded }));
      return s;
    });
    await shot('05-done');

    consoleErrors = events.filter((e) => e.method === 'Runtime.exceptionThrown').length;
    const report = { generatedAt: new Date().toISOString(), checks, failed: checks.filter((c) => !c.ok).length, consoleErrors };
    fs.writeFileSync(path.join(OUT, 'verify.json'), JSON.stringify(report, null, 2));
    console.log(JSON.stringify(report, null, 2));
    if (report.failed) process.exitCode = 1;
    cdp.ws.close();
  } finally {
    try { child.kill(); } catch (_) {}
    await sleep(600);
    try { spawn('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true }); } catch (_) {}
  }
}

main().catch((e) => {
  console.error('ONBOARDING_PROD_CHECK_FAILED', e && e.stack || e);
  process.exit(2);
});
