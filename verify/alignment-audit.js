const PORT = 9333;
const fs = require('fs');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  let pages;
  for (let i = 0; i < 50; i++) {
    try {
      pages = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      if (pages && pages.some((p) => p.title === 'Voicelet')) break;
    } catch (_) {}
    await sleep(300);
  }
  const page = pages && pages.find((p) => p.title === 'Voicelet');
  if (!page) throw new Error('no main page');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const send = (method, params) => new Promise((res) => {
    const mid = ++id;
    pending.set(mid, res);
    ws.send(JSON.stringify({ id: mid, method, params: params || {} }));
  });
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      pending.get(m.id)(m.result);
      pending.delete(m.id);
    }
  };
  await new Promise((r) => (ws.onopen = r));
  await send('Runtime.enable');
  await send('Page.enable');
  await sleep(700);

  const expr = `(() => {
    const app0=document.querySelector('#app'); const ob0=document.querySelector('#onboard');
    if(ob0) ob0.classList.add('hidden'); if(app0) app0.style.display='';
    const out = [];
    const fontCanvas = document.createElement('canvas').getContext('2d');
    const optical = (el, sample) => {
      const cs = getComputedStyle(el);
      const fs = parseFloat(cs.fontSize) || 13;
      const lh = parseFloat(cs.lineHeight) || fs * 1.5;
      const range = document.createRange();
      range.selectNodeContents(el);
      const rects = [...range.getClientRects()].filter(r => r.width > 0 && r.height > 0);
      if (!rects.length) return null;
      const r = rects[0];
      const lineCenter = r.top + r.height / 2;
      fontCanvas.font = cs.fontStyle + ' ' + cs.fontWeight + ' ' + cs.fontSize + ' ' + cs.fontFamily;
      let m;
      try { m = fontCanvas.measureText(sample || '国'); } catch (_) { m = null; }
      let inkCenter = lineCenter - fs * 0.08;
      if (m && m.actualBoundingBoxAscent != null) {
        const fa = m.fontBoundingBoxAscent != null ? m.fontBoundingBoxAscent : m.actualBoundingBoxAscent;
        const fd = m.fontBoundingBoxDescent != null ? m.fontBoundingBoxDescent : m.actualBoundingBoxDescent;
        const baseline = r.top + (r.height - (fa + fd)) / 2 + fa;
        inkCenter = baseline - (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2;
      }
      return { top: r.top, height: r.height, lineCenter, inkCenter, fontSize: fs, lineHeight: lh };
    };
    const add = (name, icon, text, sample, tolerance) => {
      if (!icon || !text) return;
      const ir = icon.getBoundingClientRect();
      const t = optical(text, sample || '国');
      if (!t || ir.width === 0) return;
      out.push({
        name,
        icon: { x: +ir.left.toFixed(2), y: +ir.top.toFixed(2), w: +ir.width.toFixed(2), h: +ir.height.toFixed(2), cy: +(ir.top + ir.height / 2).toFixed(2) },
        text: { x: +t.top.toFixed(2), top: +t.top.toFixed(2), h: +t.height.toFixed(2), cy: +t.inkCenter.toFixed(2) },
        deltaY: +((ir.top + ir.height / 2) - t.inkCenter).toFixed(2),
        gap: +((t.top >= 0 ? 0 : 0) + 0).toFixed(2),
        horizontal: (() => {
          const tr = document.createRange(); tr.selectNodeContents(text);
          const rr = [...tr.getClientRects()].filter(x => x.width > 0 && x.height > 0)[0];
          return rr ? +((rr.left - ir.right)).toFixed(2) : null;
        })(),
        tolerance: tolerance || 0.75
      });
    };
    const textRangeAfter = (icon, container) => {
      if (!icon || !container) return null;
      const range = document.createRange();
      range.setStartAfter(icon);
      range.setEnd(container, container.childNodes.length);
      if (!range.toString().trim()) return null;
      return range;
    };
    const pairAfterIcon = (name, container, icon, sample, tol) => {
      if (!icon) return;
      const range = textRangeAfter(icon, container);
      if (!range) return;
      const t = opticalRange(range, sample || '国');
      if (!t) return;
      const ir = icon.getBoundingClientRect();
      out.push({
        name,
        icon: { x: +ir.left.toFixed(2), y: +ir.top.toFixed(2), w: +ir.width.toFixed(2), h: +ir.height.toFixed(2), cy: +(ir.top + ir.height / 2).toFixed(2) },
        text: { top: +t.top.toFixed(2), h: +t.height.toFixed(2), cy: +t.inkCenter.toFixed(2) },
        deltaY: +((ir.top + ir.height / 2) - t.inkCenter).toFixed(2),
        horizontal: +((t.left - ir.right)).toFixed(2),
        tolerance: tol || 0.75
      });
    };
    const opticalRange = (range, sample) => {
      const rects = [...range.getClientRects()].filter(r => r.width > 0 && r.height > 0);
      if (!rects.length) return null;
      const r = rects[0];
      const node = range.startContainer.nodeType === 3 ? range.startContainer.parentElement : range.startContainer;
      const cs = getComputedStyle(node);
      const fs = parseFloat(cs.fontSize) || 13;
      fontCanvas.font = cs.fontStyle + ' ' + cs.fontWeight + ' ' + cs.fontSize + ' ' + cs.fontFamily;
      let m;
      try { m = fontCanvas.measureText(sample || '国'); } catch (_) { m = null; }
      const lh = parseFloat(cs.lineHeight) || fs * 1.5;
      let inkCenter = r.top + r.height / 2 - fs * 0.08;
      if (m && m.actualBoundingBoxAscent != null) {
        const fa = m.fontBoundingBoxAscent != null ? m.fontBoundingBoxAscent : m.actualBoundingBoxAscent;
        const fd = m.fontBoundingBoxDescent != null ? m.fontBoundingBoxDescent : m.actualBoundingBoxDescent;
        const baseline = r.top + (r.height - (fa + fd)) / 2 + fa;
        inkCenter = baseline - (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2;
      }
      return { top: r.top, left: r.left, height: r.height, lineCenter: r.top + r.height / 2, inkCenter, fontSize: fs };
    };

    // topbar
    add('topbar-logo-name', document.querySelector('.titlebar .logo'), document.querySelector('.titlebar .name'), 'V', 0.75);
    const dot = document.querySelector('.pill .status-dot');
    const chipText = document.querySelector('#chip-state .chip-text');
    if (dot && chipText) {
      const dr = dot.getBoundingClientRect();
      const t = optical(chipText, '国');
      if (t) out.push({ name: 'chip-dot', icon: { cy: +(dr.top + dr.height / 2).toFixed(2), w: +dr.width.toFixed(2) }, text: { cy: +t.inkCenter.toFixed(2) }, deltaY: +((dr.top + dr.height / 2) - t.inkCenter).toFixed(2), tolerance: 0.75 });
    }
    // mic test status dot
    const micDot = document.querySelector('#miccheck .micdot');
    const micTxt = document.querySelector('#micchecktxt');
    if (micDot && micTxt) {
      const dr = micDot.getBoundingClientRect();
      const t = optical(micTxt, '国');
      if (t) out.push({ name: 'mic-dot', icon: { cy: +(dr.top + dr.height / 2).toFixed(2), w: +dr.width.toFixed(2) }, text: { cy: +t.inkCenter.toFixed(2) }, deltaY: +((dr.top + dr.height / 2) - t.inkCenter).toFixed(2), tolerance: 0.75 });
    }
    // nav
    [...document.querySelectorAll('.navitem')].forEach((el, i) => pairAfterIcon('nav-' + i, el, el.querySelector('svg.ic'), '通', 0.75));
    // group headings
    [...document.querySelectorAll('.group h3')].forEach((el, i) => pairAfterIcon('h3-' + i, el, el.querySelector('svg.ic'), '国', 0.75));
    // buttons/minis with icon
    [...document.querySelectorAll('.btn, .mini')].forEach((el, i) => {
      const ic = el.querySelector('svg.ic');
      if (ic) pairAfterIcon('button-' + i, el, ic, '国', 0.75);
    });
    // switch rows
    [...document.querySelectorAll('.row.switch-row')].forEach((el, i) => {
      const label = el.querySelector('.lbl');
      const track = el.querySelector('.switch .track');
      if (!label || !track) return;
      const t = optical(label, '国');
      if (!t) return;
      const tr = track.getBoundingClientRect();
      out.push({ name: 'switch-' + i, icon: { cy: +(tr.top + tr.height / 2).toFixed(2), w: +tr.width.toFixed(2), h: +tr.height.toFixed(2) }, text: { cy: +t.inkCenter.toFixed(2) }, deltaY: +((tr.top + tr.height / 2) - t.inkCenter).toFixed(2), tolerance: 0.75 });
    });
    // log modal (show briefly)
    const logm = document.querySelector('#logmodal');
    if (logm) {
      logm.classList.add('open');
      const lt = logm.querySelector('#logtitle');
      const li = lt && lt.querySelector('svg.ic');
      if (lt && li) pairAfterIcon('log-title', lt, li, '国', 0.75);
      logm.classList.remove('open');
    }
    // download modal (show)
    const modal = document.querySelector('#dlmodal');
    if (modal) {
      modal.classList.add('open');
      const icon = modal.querySelector('.dlicon');
      const title = modal.querySelector('#dltitle');
      if (icon && title) {
        const ir = icon.getBoundingClientRect();
        const t = optical(title, '国');
        out.push({ name: 'download-title', icon: { cy: +(ir.top + ir.height / 2).toFixed(2), w: +ir.width.toFixed(2), h: +ir.height.toFixed(2) }, text: { cy: +t.inkCenter.toFixed(2) }, deltaY: +((ir.top + ir.height / 2) - t.inkCenter).toFixed(2), tolerance: 0.75 });
      }
    }
    // onboarding (show)
    const ob = document.querySelector('#onboard');
    const app = document.querySelector('#app');
    if (ob) {
      ob.classList.remove('hidden');
      if (app) app.style.display = 'none';
      const h = ob.querySelector('h1');
      const g = h && h.querySelector('.brand-glyph');
      if (h && g) pairAfterIcon('onboarding-title', h, g, '欢', 3.0);
    }
    const failed = out.filter(x => x.deltaY != null && Math.abs(x.deltaY) > x.tolerance);
    return JSON.stringify({ rows: out, failed });
  })()`;

  const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true });
  if (r.exceptionDetails) {
    console.log('EXC', JSON.stringify(r.exceptionDetails));
    process.exit(1);
  }
  const data = JSON.parse(r.result.value);
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/alignment-main.json', JSON.stringify(data, null, 2));
  console.log('MEASURED', data.rows.length, 'FAILED', data.failed.length);
  data.failed.forEach((x) => console.log('FAIL', x.name, x.deltaY, x.tolerance));
  // screenshots: onboarding / modal / switch rows / topbar
  await send('Runtime.evaluate', { expression: "document.querySelector('#dlmodal').classList.remove('open');" });
  await sleep(200);
  let s = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/onboarding.png', Buffer.from(s.data, 'base64'));
  await send('Runtime.evaluate', { expression: "document.querySelector('#onboard').classList.add('hidden'); document.querySelector('#app').style.display=''; document.querySelector('#dlmodal').classList.add('open');" });
  await sleep(300);
  s = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/download-modal.png', Buffer.from(s.data, 'base64'));
  await send('Runtime.evaluate', { expression: "document.querySelector('#dlmodal').classList.remove('open'); document.querySelector('#sw-desktop-bar').closest('.row').scrollIntoView({block:'center'});" });
  await sleep(300);
  s = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/switch-rows.png', Buffer.from(s.data, 'base64'));
  await send('Runtime.evaluate', { expression: "document.querySelector('.content').scrollTop=0" });
  await sleep(200);
  s = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/main-topbar.png', Buffer.from(s.data, 'base64'));
  await send('Runtime.evaluate', { expression: "document.documentElement.classList.add('dark')" });
  await sleep(200);
  s = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/main-dark.png', Buffer.from(s.data, 'base64'));
  await send('Runtime.evaluate', { expression: "document.documentElement.classList.remove('dark')" });
  console.log('SHOTS');
  ws.close();
  process.exit(data.failed.length ? 1 : 0);
})().catch((e) => { console.error('ERR', String(e)); process.exit(1); });
