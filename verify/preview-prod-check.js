const { spawn, spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const OUT = process.env.PREVIEW_OUT || path.join(ROOT, 'docs/evidence/2026-11-27-m11-bugfix/BUG-074');
const PORT = 9347;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function captureOrSkip(cdp, outFile) {
  try {
    const shot = await Promise.race([
      cdp.send('Page.captureScreenshot', { format: 'png' }),
      new Promise((_, rej) => setTimeout(() => rej(new Error('screenshot timeout')), 1500)),
    ]);
    fs.writeFileSync(outFile, Buffer.from(shot.data, 'base64'));
  } catch (e) {
    console.error('PREVIEW_PROD screenshot skipped:', e && e.message || String(e));
  }
}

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
  const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  cfg.settings.desktop_preview = true;
  cfg.settings.desktop_bar = false;
  cfg.settings.out = 'clip';
  fs.writeFileSync(cfgPath, JSON.stringify(cfg, null, 2));
  // 不喂真实 WAV：app/data/last.wav 随用户使用变化，识别定稿会覆盖本测试注入的流式样本。
  const child = spawn(EXE, ['--overlay-test=preview'], {
    cwd: STAGE,
    windowsHide: true,
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  });
  let ws;
  try {
    let targets;
    let page;
    for (let i = 0; i < 160; i++) {
      try {
        targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page' && t.title === 'Voicelet Preview');
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('Voicelet Preview target not found: ' + (targets || []).map((t) => t.title).join('|'));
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
      if (await ev(`!!document.querySelector('.card') && typeof window.__pvArm === 'function'`)) break;
      await sleep(100);
    }
    await ev(`(() => { window.__pvArm({}); window.__pvLevel(0.6); return true; })()`);
    await sleep(420);
    // 无真实 WAV 时预览窗隐藏，WebView2 不推进 CSS transition，7→11px 会停在起点。
    // 这里只量几何标记，先关掉该过渡（真实显示/动效由录屏实测另验）。
    await ev(`(() => { const s = document.querySelector('.rec-shape'); if (s) s.style.transition = 'none'; return true; })()`);
    const marker = JSON.parse(await ev(`(() => {
      const card = document.querySelector('.card');
      const shape = document.querySelector('.rec-shape');
      const cs = shape ? getComputedStyle(shape) : null;
      return JSON.stringify({
        state: card ? card.dataset.state : '',
        shape: !!shape,
        width: cs ? cs.width : '',
        height: cs ? cs.height : '',
        radius: cs ? cs.borderRadius : '',
        bars: document.querySelectorAll('.bars').length,
        dots: document.querySelectorAll('.dot').length,
        animation: cs ? cs.animationName : ''
      });
    })()`));
    await captureOrSkip(cdp, path.join(OUT, 'listening-marker.png'));

    const sample = '你好，世界，今天天气不错，我们出去玩吧';
    await ev(`window.__pvPartial(${JSON.stringify(sample)})`);
    await sleep(650);
    const punctuation = JSON.parse(await ev(`(() => {
      const t = document.querySelector('#txt');
      const text = t ? t.textContent : '';
      return JSON.stringify({
        text,
        hasPunct: /[，、]/.test(text),
        hasComma: text.includes('你好，世界'),
        spans: t ? t.querySelectorAll('.ch,.sw').length : 0,
        state: document.querySelector('.card') ? document.querySelector('.card').dataset.state : ''
      });
    })()`));
    await captureOrSkip(cdp, path.join(OUT, 'live-punct.png'));

    const markerOk = marker.state === 'listening' && marker.shape &&
      Math.abs(parseFloat(marker.width) - 11) < 0.5 &&
      Math.abs(parseFloat(marker.height) - 11) < 0.5 &&
      /3(?:\.\d+)?px/.test(marker.radius) && marker.bars === 0 && marker.dots === 0;
    const result = {
      ok: markerOk &&
        punctuation.hasPunct && punctuation.hasComma && punctuation.state === 'listening',
      marker,
      punctuation,
      sample,
      sampleSource: 'docs/evidence/2026-11-26-preview-punctuation/formatted-live-preview.txt',
    };
    fs.writeFileSync(path.join(OUT, 'live-punct.json'), JSON.stringify(result, null, 2));
    fs.writeFileSync(path.join(OUT, 'marker.json'), JSON.stringify({
      ok: markerOk,
      marker,
    }, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!result.ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true }); } catch (_) {}
    await sleep(800);
  }
})().catch((e) => { console.error('PREVIEW_MARKER_CHECK_ERR', e && e.stack || String(e)); process.exit(1); });
