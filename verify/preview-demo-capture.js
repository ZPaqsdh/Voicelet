const fs = require('fs');
const path = require('path');

const PORT = process.env.CDP_PORT || '9263';
const OUT = process.env.PREVIEW_OUT || 'D:/AAA/APP/Voicelet/docs/evidence/2026-11-24-live-preview/demo/collapse';
const DURATION = +(process.env.PREVIEW_CAPTURE_MS || 9000);

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  let targets;
  for (let i = 0; i < 300; i++) {
    try { targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); if (targets) break; } catch (e) {}
    await sleep(50);
  }
  if (!targets) throw new Error('no CDP targets');
  let t = null;
  for (let i = 0; i < 200 && !t; i++) {
    t = targets.find(x => x.title === 'Voicelet Preview');
    if (t) break;
    await sleep(50);
    try { targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); } catch (e) {}
  }
  if (!t) throw new Error('preview target not found: ' + targets.map(x => x.title).join('|'));
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  let id = 0; const pend = new Map();
  const send = (m, p) => new Promise(res => { const mid = ++id; pend.set(mid, res); ws.send(JSON.stringify({ id: mid, method: m, params: p || {} })); });
  ws.onmessage = ev => { const m = JSON.parse(ev.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m.result); pend.delete(m.id); } };
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; setTimeout(rej, 3000); });
  await send('Runtime.enable');
  await send('Page.enable');
  const ev = async expr => {
    const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) return null;
    return r.result ? r.result.value : null;
  };
  const stateExpr = `(function(){
    var c=document.querySelector('.card'), t=document.querySelector('#txt'), m=document.querySelector('#meta');
    if(!c) return '{}';
    var cs=getComputedStyle(c), dot=document.querySelector('.dot');
    return JSON.stringify({
      state:c.dataset.state||'', text:t?t.textContent:'', meta:m?m.textContent:'',
      cls:c.className, voice:c.dataset.voice||'', h:Math.round(c.getBoundingClientRect().height),
      opacity:cs.opacity, transform:cs.transform, dotAnim:dot?getComputedStyle(dot).animationName:'',
      check:getComputedStyle(document.querySelector('.check')).display,
      spans:t?t.querySelectorAll('.ch,.sw').length:0
    });
  })()`;
  const started = Date.now();
  const timeline = [];
  let lastKey = '';
  let frame = 0;
  while (Date.now() - started < DURATION) {
    const raw = await ev(stateExpr);
    if (!raw) { await sleep(50); continue; }
    const s = JSON.parse(raw);
    const key = s.state + '|' + s.text + '|' + s.cls + '|' + s.meta;
    const sending = /send-/.test(s.cls);
    if (key !== lastKey || sending) {
      lastKey = key;
      const rec = { t: Date.now() - started, ...s };
      timeline.push(rec);
      if (s.state !== 'hidden') {
        const shot = await send('Page.captureScreenshot', { format: 'png' });
        if (shot && shot.data) {
          const name = `frame-${String(++frame).padStart(3, '0')}-${s.state}.png`;
          fs.writeFileSync(path.join(OUT, name), Buffer.from(shot.data, 'base64'));
          rec.file = name;
        }
      }
    }
    await sleep(sending ? 35 : 60);
  }
  fs.writeFileSync(path.join(OUT, 'timeline.json'), JSON.stringify(timeline, null, 2));
  console.log(JSON.stringify({ target: t.title, frames: frame, events: timeline.length, out: OUT }));
  ws.close(); process.exit(0);
})().catch(e => { console.error('PREVIEW_CAPTURE_ERR', e && e.stack || String(e)); process.exit(1); });
