const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const OUT = path.join(ROOT, '_tmp/preview-model-gate.json');
const PORT = 9352;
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
  execFileSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(ROOT, 'verify/_stage-voicelet.ps1')], { stdio: 'pipe' });

  const fixture = path.join(ROOT, '_tmp/models-no-preview');
  fs.rmSync(fixture, { recursive: true, force: true });
  fs.mkdirSync(fixture, { recursive: true });
  const sense = path.join(ROOT, 'models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09');
  if (!fs.existsSync(sense)) throw new Error('missing SenseVoice model: ' + sense);
  fs.symlinkSync(sense, path.join(fixture, 'sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09'), 'junction');

  const cfgPath = path.join(STAGE, 'config.json');
  const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  cfg.onboarded = true;
  cfg.settings.engine = 'sensevoice';
  cfg.settings.mdir = fixture;
  cfg.settings.desktop_preview = false;
  cfg.settings.desktop_bar = false;
  cfg.settings.out = 'clip';
  fs.writeFileSync(cfgPath, JSON.stringify(cfg, null, 2));

  const child = spawn(EXE, [], {
    cwd: STAGE,
    windowsHide: true,
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  });
  let ws;
  try {
    let page;
    for (let i = 0; i < 160; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page' && t.title === 'Voicelet');
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('Voicelet main target not found');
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
      if (await ev(`typeof send==='function' && !!document.querySelector('#sw-desktop-preview')`)) break;
      await sleep(100);
    }
    for (let i = 0; i < 30; i++) {
      const ready = await ev(`document.querySelector('#pv-model-state') && document.querySelector('#pv-model-state').textContent.indexOf('未下载') >= 0`);
      if (ready) break;
      await sleep(100);
    }
    await sleep(500);
    const before = JSON.parse(await ev(`(() => {
      const prev = document.querySelector('#sw-desktop-preview');
      const st = document.querySelector('#pv-model-state');
      return JSON.stringify({ disabled: prev ? prev.disabled : null, state: st ? st.textContent : '',
        recDisabled: document.querySelector('#fpbtn') ? document.querySelector('#fpbtn').disabled : null,
        preview: S.settings.desktop_preview, engine: S.settings.engine,
        downloaded: S.downloaded });
    })()`));

    await ev(`S.settings.desktop_preview=true; S.settings.desktop_bar=false; S.settings.out='clip'; save(); true`);
    await sleep(900);
    await ev(`send({cmd:'startRec'}); true`);
    await sleep(1500);
    const logPath = path.join(STAGE, 'data/logs/voicelet.log');
    const log = fs.existsSync(logPath) ? fs.readFileSync(logPath, 'utf8') : '';
    const rejected = log.includes('[preview] StartRec rejected: model missing');
    const result = {
      ok: before.disabled === true && /未下载/.test(before.state) && rejected,
      before,
      rejected,
      logTail: log.split(/\r?\n/).slice(-8),
    };
    fs.writeFileSync(OUT, JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(800);
  }
})().catch((e) => { console.error('PREVIEW_MODEL_GATE_ERR', e && e.stack || String(e)); process.exit(1); });
