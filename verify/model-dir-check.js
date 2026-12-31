const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const OUT = path.join(ROOT, 'docs/evidence/2026-11-27-m11-bugfix/BUG-019');
const FIX = path.join(ROOT, '_tmp/2026-11-27-m11-bugfix/BUG-019/model-fixture');
const MODEL = path.join(ROOT, 'models/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09');
const PORT = 9345;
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

function stageFixture() {
  fs.mkdirSync(FIX, { recursive: true });
  const link = path.join(FIX, 'sherpa-onnx-sense-voice-fixture');
  try { fs.rmdirSync(link); } catch (_) {}
  fs.symlinkSync(MODEL, link, 'junction');
  const empty = path.join(FIX, 'empty-invalid');
  fs.mkdirSync(empty, { recursive: true });
  return { link, empty };
}

(async () => {
  if (!fs.existsSync(EXE)) throw new Error('missing stage exe: run verify/_stage-voicelet.ps1 first');
  fs.mkdirSync(OUT, { recursive: true });
  const cfgPath = path.join(STAGE, 'config.json');
  const logPath = path.join(STAGE, 'data/logs/voicelet.log');
  const { link: validDir, empty: invalidDir } = stageFixture();
  const before = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  const child = spawn(EXE, ['--no-tray'], {
    cwd: STAGE,
    windowsHide: true,
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  });
  let ws;
  try {
    let targets;
    for (let i = 0; i < 100; i++) {
      try {
        targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        if (targets.some((t) => t.type === 'page' && t.title === 'Voicelet')) break;
      } catch (_) {}
      await sleep(150);
    }
    const page = targets && targets.find((t) => t.type === 'page' && t.title === 'Voicelet');
    if (!page) throw new Error('Voicelet main target not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    for (let i = 0; i < 80; i++) {
      if (await ev(`!!document.querySelector('#mdir') && !!window.S`)) break;
      await sleep(100);
    }
    const setDir = async (p) => ev(`(() => {
      const el = document.querySelector('#mdir');
      el.value = ${JSON.stringify(p)};
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return true;
    })()`);

    await setDir(invalidDir);
    await sleep(1000);
    const invalidCfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
    const invalidUi = JSON.parse(await ev(`JSON.stringify({
      value: document.querySelector('#mdir').value,
      toast: (document.querySelector('.tst .ttx') || {}).textContent || ''
    })`));

    await setDir(validDir);
    await sleep(1500);
    const validCfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
    const validModel = JSON.parse(await ev(`(async () => {
      send({ cmd: 'getModel' });
      await new Promise(r => setTimeout(r, 700));
      return JSON.stringify({
        value: document.querySelector('#mdir').value,
        dest: (document.querySelector('#dl-dest') || {}).textContent || '',
        ready: window.__modelReady || {},
        engine: S.settings.engine,
        mdir: S.settings.mdir
      });
    })()`));

    try { ws.close(); } catch (_) {}
    ws = null;
    try { child.kill(); } catch (_) {}
    await sleep(900);

    // Immediate effect: start a WAV self-test with the new stage config.
    const logStart = fs.existsSync(logPath) ? fs.statSync(logPath).size : 0;
    const wav = path.join(ROOT, 'docs/evidence/2026-12-22-approx-numeral/tts-liang3.wav');
    const wavChild = spawn(EXE, [`--bar-wav-test=${wav}`], { cwd: STAGE, windowsHide: true });
    let wavLog = '';
    const deadline = Date.now() + 45000;
    while (Date.now() < deadline) {
      await sleep(400);
      if (fs.existsSync(logPath)) {
        const fd = fs.openSync(logPath, 'r');
        const size = fs.statSync(logPath).size;
        const buf = Buffer.alloc(Math.max(0, size - logStart));
        fs.readSync(fd, buf, 0, buf.length, logStart);
        fs.closeSync(fd);
        wavLog = buf.toString('utf8');
        if (/\[bar-wav-test\] (完成|失败)/.test(wavLog)) break;
      }
    }
    try { wavChild.kill(); } catch (_) {}
    await sleep(500);
    const wavPass = /\[bar-wav-test\] 完成 .*输出(\d+)字/.test(wavLog);
    const result = {
      ok: invalidCfg.settings.mdir === before.settings.mdir &&
        /没有找到支持的模型|缺少：/.test(invalidUi.toast) &&
        validCfg.settings.mdir === validDir &&
        validCfg.settings.engine === 'sensevoice' &&
        validModel.ready.sensevoice === true &&
        validModel.dest.includes('sherpa-onnx-sense-voice-fixture') &&
        wavPass,
      invalid: { configMdir: invalidCfg.settings.mdir, ui: invalidUi },
      valid: { configMdir: validCfg.settings.mdir, configEngine: validCfg.settings.engine, ui: validModel },
      wavLogTail: wavLog.split(/\r?\n/).filter(Boolean).slice(-8),
    };
    fs.writeFileSync(path.join(OUT, 'model-dir.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(500);
  }
})().catch((e) => { console.error('MODEL_DIR_CHECK_ERR', e && e.stack || String(e)); process.exit(1); });
