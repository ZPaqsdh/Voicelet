const { spawn, spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const OUT = process.env.PREVIEW_MULTILINE_OUT || path.join(ROOT, '_tmp/preview-multiline');
const PORT = 9354;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function captureOrSkip(cdp, outFile) {
  try {
    const shot = await Promise.race([
      cdp.send('Page.captureScreenshot', { format: 'png' }),
      new Promise((_, rej) => setTimeout(() => rej(new Error('screenshot timeout')), 1500)),
    ]);
    fs.writeFileSync(outFile, Buffer.from(shot.data, 'base64'));
  } catch (e) {
    // 截图只是辅助证据；WebView2 窗口不可见时 captureScreenshot 可能不返回，不能卡死布局门禁。
    console.error('PREVIEW_MULTILINE screenshot skipped:', e && e.message || String(e));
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
  fs.mkdirSync(OUT, { recursive: true });
  const cfgPath = path.join(STAGE, 'config.json');
  const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  cfg.settings.desktop_preview = true;
  cfg.settings.desktop_bar = false;
  cfg.settings.out = 'clip';
  fs.writeFileSync(cfgPath, JSON.stringify(cfg, null, 2));

  const child = spawn(EXE, ['--overlay-test=preview'], {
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
        page = targets.find((t) => t.type === 'page' && t.title === 'Voicelet Preview');
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('Voicelet Preview target not found');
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
      if (await ev(`typeof window.__pvArm === 'function'`)) break;
      await sleep(100);
    }
    const measure = async () => JSON.parse(await ev(`(() => {
      const txt = document.querySelector('#txt');
      const win = document.querySelector('#txtWindow');
      const meta = document.querySelector('#meta');
      const card = document.querySelector('.card');
      const tr = win.getBoundingClientRect();
      const mr = meta.getBoundingClientRect();
      const cr = card.getBoundingClientRect();
      const lh = parseFloat(getComputedStyle(txt).lineHeight) || 1;
      return JSON.stringify({
        state: card.dataset.state,
        visibleLines: Math.round(tr.height / lh),
        contentLines: Math.round(txt.getBoundingClientRect().height / lh),
        txtBottom: +tr.bottom.toFixed(2),
        metaTop: +mr.top.toFixed(2),
        cardH: +cr.height.toFixed(2),
        scrollH: win.scrollHeight,
        clientH: win.clientHeight,
        scrollTop: win.scrollTop,
        noScrollbar: win.offsetWidth === win.clientWidth,
        overlap: tr.bottom > mr.top + 0.5
      });
    })()`));

    await ev(`window.__pvArm({}); window.__pvLevel(0.6); true`);
    await sleep(250);
    const one = '你好，世界';
    await ev(`window.__pvPartial(${JSON.stringify(one)})`);
    // 隐藏的 WebView2 会把 50ms 定时器节流到约 1s；等过节流窗，避免布局门禁偶发假阴性。
    await sleep(1300);
    const oneLine = await measure();

    const two = '12345671234567123456712345671234567123456712345678912345789112345678911234567891123456789';
    await ev(`window.__pvPartial(${JSON.stringify(two)})`);
    await sleep(1300);
    const twoLines = await measure();
    await captureOrSkip(cdp, path.join(OUT, 'two-lines.png'));

    await ev(`window.__pvPartial(${JSON.stringify(two.repeat(4))})`);
    await sleep(650);
    const manyLines = await measure();
    await captureOrSkip(cdp, path.join(OUT, 'many-lines.png'));

    const ok = oneLine.visibleLines === 1 && oneLine.contentLines === 1 && !oneLine.overlap && oneLine.noScrollbar &&
      twoLines.visibleLines === 2 && twoLines.contentLines === 2 && !twoLines.overlap && twoLines.noScrollbar &&
      manyLines.visibleLines === 3 && manyLines.contentLines >= 4 && !manyLines.overlap && manyLines.noScrollbar &&
      manyLines.scrollH > manyLines.clientH && manyLines.scrollTop > 0 &&
      oneLine.cardH < twoLines.cardH && twoLines.cardH < manyLines.cardH;
    const result = { ok, oneLine, twoLines, manyLines, two, viewport: 'real Wry preview' };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true }); } catch (_) {}
    await sleep(800);
  }
})().catch((e) => { console.error('PREVIEW_MULTILINE_ERR', e && e.stack || String(e)); process.exit(1); });
