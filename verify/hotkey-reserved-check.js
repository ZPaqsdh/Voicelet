const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const OUT = path.join(ROOT, 'docs/evidence/2026-11-27-m11-bugfix/BUG-080');
const PORT = 9344;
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
      if (await ev(`typeof validateHotkey === 'function' && !!window.S`)) break;
      await sleep(100);
    }
    const blockedCases = [
      ['Win + KeyA', 'KeyA', ['Win']],
      ['Escape', 'Escape', []],
      ['Alt + Tab', 'Tab', ['Alt']],
      ['Alt + F4', 'F4', ['Alt']],
      ['Shift + F10', 'F10', ['Shift']],
      ['Alt + Space', 'Space', ['Alt']],
      ['Ctrl + Space', 'Space', ['Ctrl']],
      ['Shift + Space', 'Space', ['Shift']],
      ['Ctrl + Alt + Delete', 'Delete', ['Ctrl', 'Alt']],
      ['Alt + Shift (裸)', '', ['Shift', '左Alt']],
      ['Ctrl + Shift (裸)', '', ['Ctrl', 'Shift']],
    ];
    const allowedCases = [
      ['左Alt 单键', 'AltLeft', []],
      ['Ctrl + Alt + V', 'KeyV', ['Ctrl', 'Alt']],
      ['F9', 'F9', []],
    ];
    const validate = await ev(`(() => {
      const blocked = ${JSON.stringify(blockedCases)};
      const allowed = ${JSON.stringify(allowedCases)};
      const out = { blocked: [], allowed: [] };
      for (const [name, main, mods] of blocked) {
        const v = validateHotkey(main, mods);
        out.blocked.push({ name, main, mods, block: v.block || '', warn: v.warn || '', ok: !!v.block });
      }
      for (const [name, main, mods] of allowed) {
        const v = validateHotkey(main, mods);
        out.allowed.push({ name, main, mods, block: v.block || '', warn: v.warn || '', ok: !v.block });
      }
      return JSON.stringify(out);
    })()`).then(JSON.parse);

    const beforeCode = before.settings.hotkey.code;
    const commit = JSON.parse(await ev(`(() => {
      const old = S.settings.hotkey;
      commitHotkey({ main: 'Escape', mods: [] });
      return JSON.stringify({ unchanged: S.settings.hotkey.code === old.code, code: S.settings.hotkey.code, old: old.code });
    })()`));

    // 后端兜底：前端绕过校验直接 save 一个 Win 组合，config 必须保持原值。
    const backend = JSON.parse(await ev(`(async () => {
      const old = JSON.parse(JSON.stringify(S.settings.hotkey));
      S.settings.hotkey = { mods: ['Win'], code: 'KeyA', label: 'Win + A', modifier_only: false };
      save();
      await new Promise(r => setTimeout(r, 900));
      S.settings.hotkey = old;
      save();
      await new Promise(r => setTimeout(r, 500));
      return JSON.stringify({ saved: true });
    })()`));
    await sleep(500);
    const after = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
    const log = fs.existsSync(logPath) ? fs.readFileSync(logPath, 'utf8') : '';
    const result = {
      ok: validate.blocked.every((x) => x.ok) && validate.allowed.every((x) => x.ok) && commit.unchanged && after.settings.hotkey.code === beforeCode && /\[hotkey\] rejected/.test(log),
      beforeCode,
      validate,
      commit,
      backend,
      configAfter: after.settings.hotkey,
      logRejected: /\[hotkey\] rejected/.test(log),
      logTail: log.split(/\r?\n/).filter(Boolean).slice(-6),
    };
    fs.writeFileSync(path.join(OUT, 'hotkey-reserved.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(800);
  }
})().catch((e) => { console.error('HOTKEY_CHECK_ERR', e && e.stack || String(e)); process.exit(1); });
