const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const OUT = path.join(ROOT, 'docs/evidence/2026-11-27-m11-bugfix/BUG-015');
const PORT = 9346;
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
  if (!fs.existsSync(EXE)) throw new Error('missing stage exe: run verify/_stage-voicelet.ps1 first');
  fs.mkdirSync(OUT, { recursive: true });
  const cfgPath = path.join(STAGE, 'config.json');
  const logPath = path.join(STAGE, 'data/logs/voicelet.log');
  const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  cfg.settings.engine = 'firered';
  cfg.downloaded.firered = false;
  fs.writeFileSync(cfgPath, JSON.stringify(cfg, null, 2));
  const histBefore = cfg.history.length;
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
      if (await ev(`!!document.querySelector('#fpbtn') && !!window.S && !!window.__modelReady`)) break;
      await sleep(100);
    }
    const readLog = () => fs.existsSync(logPath) ? fs.readFileSync(logPath, 'utf8') : '';
    const state0 = JSON.parse(await ev(`JSON.stringify({
      disabled: document.querySelector('#fpbtn').disabled,
      engine: S.settings.engine,
      downloaded: S.downloaded,
      history: S.history.length,
      title: document.querySelector('#fpbtn').title
    })`));
    const rejectBefore = (readLog().match(/\[model\] StartRec rejected/g) || []).length;
    await ev(`send({cmd:'startRec'})`);
    await sleep(700);
    const stateRejected = JSON.parse(await ev(`JSON.stringify({ state: runtime.state, history: S.history.length })`));
    const rejectAfter = (readLog().match(/\[model\] StartRec rejected/g) || []).length;

    const switched = await ev(`switchEngine('sensevoice')`);
    await sleep(1200);
    const state1 = JSON.parse(await ev(`JSON.stringify({
      disabled: document.querySelector('#fpbtn').disabled,
      engine: S.settings.engine,
      downloaded: S.downloaded
    })`));
    await ev(`send({cmd:'startRec'})`);
    await sleep(600);
    const stateRec = await ev(`runtime.state`);
    await ev(`send({cmd:'stopRec'})`);
    await sleep(1800);
    const log = readLog();
    const result = {
      ok: state0.disabled === true &&
        state0.engine === 'firered' &&
        rejectAfter === rejectBefore + 1 &&
        stateRejected.history === histBefore &&
        switched === true &&
        state1.disabled === false &&
        state1.engine === 'sensevoice' &&
        stateRec === 'rec',
      state0,
      stateRejected,
      rejectCount: { before: rejectBefore, after: rejectAfter },
      switched,
      state1,
      stateRec,
      logTail: log.split(/\r?\n/).filter(Boolean).slice(-10),
    };
    fs.writeFileSync(path.join(OUT, 'model-gate.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(800);
  }
})().catch((e) => { console.error('MODEL_GATE_CHECK_ERR', e && e.stack || String(e)); process.exit(1); });
