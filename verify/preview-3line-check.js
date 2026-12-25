const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, '_tmp', 'preview-3line');
const PORT = 9368;
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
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
  fs.mkdirSync(OUT, { recursive: true });
  const child = spawn(EDGE, [
    '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${path.join(ROOT, '_tmp', 'preview-3line-profile')}`,
    'file:///D:/AAA/APP/Voicelet/app/ui/preview.html',
  ], { windowsHide: true });
  let ws;
  try {
    let page;
    for (let i = 0; i < 100; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page' && t.title === 'Voicelet Preview');
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('preview target not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    await cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__sent=[];window.ipc={postMessage:function(s){window.__sent.push(JSON.parse(s));}};` });
    await cdp.send('Page.reload');
    await sleep(500);
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 520, height: 120, deviceScaleFactor: 1, mobile: false,
    });
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    for (let i = 0; i < 40; i++) {
      if (await ev(`typeof window.__pvArm === 'function'`)) break;
      await sleep(100);
    }

    const measure = async () => JSON.parse(await ev(`(() => {
      const txt=document.querySelector('#txt'), win=document.querySelector('#txtWindow'), meta=document.querySelector('#meta'), card=document.querySelector('.card');
      const tr=win.getBoundingClientRect(), mr=meta.getBoundingClientRect(), cr=card.getBoundingClientRect();
      const lh=parseFloat(getComputedStyle(txt).lineHeight)||1;
      return JSON.stringify({
        state:card.dataset.state,
        innerH:innerHeight,
        visibleLines:Math.round(tr.height/lh),
        contentLines:Math.round(txt.getBoundingClientRect().height/lh),
        cardH:+cr.height.toFixed(2),
        textLen:txt.textContent.length,
        textHead:txt.textContent.slice(0,30),
        cssH:getComputedStyle(txt).height,
        cssOverflow:getComputedStyle(txt).overflow,
        cssWhite:getComputedStyle(txt).whiteSpace,
        width:+tr.width.toFixed(1),
        scrollW:txt.scrollWidth,
        display:getComputedStyle(txt).display,
        children:txt.children.length,
        lastRect:(function(){var e=txt.lastElementChild;if(!e)return null;var r=e.getBoundingClientRect();return {top:+r.top.toFixed(1),bottom:+r.bottom.toFixed(1),h:+r.height.toFixed(1)};})(),
        clientH:win.clientHeight,
        scrollH:win.scrollHeight,
        scrollTop:win.scrollTop,
        noScrollbar:win.offsetWidth===win.clientWidth,
        overlap:tr.bottom>mr.top+0.5
      });
    })()`));

    const cases = [];
    for (const [name, text] of [
      ['one', '你好，世界'],
      ['two', '这是一段两行以上的流式预览文字，用来确认正文会在固定窗口里正常换行，而不是只显示一行。'],
      ['ten', '这是一段很长的流式预览文字，用来确认超过三行以后旧字会从上面滚出去，新字留在底部。'.repeat(4)],
    ]) {
      await ev(`window.__pvArm({}); window.__pvPartial(${JSON.stringify(text)}); true`);
      await sleep(300);
      cases.push({ name, ...(await measure()) });
    }
    const sent = JSON.parse(await ev(`JSON.stringify(window.__sent)`));
    const pvHs = sent.filter((x) => x.cmd === 'pvH').map((x) => x.h);
    // BUG-117：窗口固定 120 高，不再通过 pvH 动态改高；卡片在固定窗口内顶部对齐向下长。
    const heightOk = pvHs.length === 0 && cases.every((c) => c.innerH === 120);
    const cardHeights = cases.map((c) => c.cardH);
    const ok = heightOk &&
      cases[0].visibleLines === 1 && cases[1].visibleLines === 2 && cases[2].visibleLines === 3 &&
      cases.every((c) => !c.overlap && c.noScrollbar) &&
      cases[0].contentLines === 1 && cases[1].contentLines === 2 &&
      cases[2].contentLines >= 4 && cases[2].scrollH > cases[2].clientH && cases[2].scrollTop > 0 &&
      true;
    const result = { ok, heightOk, pvHs, cases, sentCount: sent.length };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!ok) process.exitCode = 1;
  } finally {
    if (ws) ws.close();
    child.kill();
  }
})().catch((e) => { console.error(e); process.exit(2); });
