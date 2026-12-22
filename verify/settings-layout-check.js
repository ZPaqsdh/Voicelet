// 设置页 switch-row 对齐检查（开发门禁）：label / 22px track / sw-label 首行中心差 <=1.1px；320px 无横向滚动。
// 用法：node verify/settings-layout-check.js（需要本机 Edge；无 Edge 时退出 2）
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const EDGE = process.env.EDGE_PATH || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const PORT = Number(process.env.SETTINGS_LAYOUT_PORT || 9411);
const PROFILE = path.join(ROOT, '_tmp', 'settings-layout-check-profile');
const PAGE = 'file:///' + path.join(ROOT, 'app', 'ui', 'index.html').replace(/\\/g, '/');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  if (!fs.existsSync(EDGE)) { console.error('SKIP: Edge not found: ' + EDGE); process.exit(2); }
  const child = spawn(EDGE, ['--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    '--window-size=1280,900', `--remote-debugging-port=${PORT}`, `--user-data-dir=${PROFILE}`, PAGE], { windowsHide: true });
  let ws;
  try {
    let page;
    for (let i = 0; i < 100; i++) {
      try { const t = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); page = t.find((x) => x.type === 'page' && x.url && x.url.includes('/app/ui/index.html')); if (page) break; } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('no page target');
    ws = new WebSocket(page.webSocketDebuggerUrl);
    let id = 0; const pending = new Map();
    await new Promise((res) => { ws.onopen = res; });
    ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
    const send = (method, params = {}) => new Promise((res) => { const mid = ++id; pending.set(mid, res); ws.send(JSON.stringify({ id: mid, method, params })); });
    await send('Runtime.enable');
    const ev = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.result?.value;

    let ready = false;
    for (let i = 0; i < 100; i++) { if (await ev(`document.readyState==='complete' && document.querySelectorAll('.row.switch-row').length>0`)) { ready = true; break; } await sleep(100); }
    if (!ready) throw new Error('page not ready');

    const raw = await ev(`JSON.stringify([...document.querySelectorAll('.row.switch-row')].map((r,i)=>{const b=e=>{const x=e.getBoundingClientRect();return {t:+x.top.toFixed(2),h:+x.height.toFixed(2),c:+(x.top+x.height/2).toFixed(2)}};const lab=r.querySelector('.lbl'),tr=r.querySelector('.track'),sw=r.querySelector('.sw-label');return {i,label:lab?lab.textContent.trim():'',lab:b(lab),track:b(tr),sw:sw&&sw.textContent.trim()?b(sw):null}}))`);
    const rows = JSON.parse(raw);
    let bad = [];
    for (const r of rows) {
      if (!r.lab || !r.track) { bad.push(`${r.label||r.i}: missing label/track`); continue; }
      const d1 = Math.abs(r.lab.c - r.track.c);
      if (d1 > 1.1) bad.push(`${r.label}: label-track center diff ${d1.toFixed(2)}px`);
      if (r.sw) { const d2 = Math.abs(r.sw.c - r.track.c); if (d2 > 1.1) bad.push(`${r.label}: sw-label-track center diff ${d2.toFixed(2)}px`); }
    }
    console.log(`rows=${rows.length} ${rows.map(r=>r.label).join(' | ')}`);
    if (bad.length) { console.error('FAIL settings-layout: ' + bad.join('; ')); process.exitCode = 1; }
    else console.log('PASS settings-layout: all 5 switch-row centers within 1.1px');

    // 文字处理无说明后并排一行：3 组 label/switch 在同一水平线，相邻可见元素间距全部 20px
    const seq = JSON.parse(await ev(`JSON.stringify([...document.querySelectorAll('.textproc-grid .lbl,.textproc-grid .track')].map(e=>{const b=e.getBoundingClientRect();return {t:+b.top.toFixed(1),l:+b.left.toFixed(1),r:+b.right.toFixed(1)}}))`));
    const sameTop = seq.length === 6 && seq.every((g) => Math.abs(g.t - seq[0].t) <= 1.1);
    const inOrder = seq.length === 6 && seq.every((g, i) => i === 0 || g.l >= seq[i - 1].r);
    const allGaps = seq.slice(1).map((g, i) => +(g.l - seq[i].r).toFixed(1));
    const gapsUniform = allGaps.length === 5 && allGaps.every((g) => Math.abs(g - 20) <= 0.6);
    if (!sameTop || !inOrder) { console.error('FAIL settings-layout: textproc elements not on one horizontal row: ' + JSON.stringify(seq)); process.exitCode = 1; }
    else if (!gapsUniform) { console.error('FAIL settings-layout: textproc gaps not uniform 20px: ' + JSON.stringify(allGaps)); process.exitCode = 1; }
    else console.log('PASS settings-layout: textproc 3 toggles on one row, all 5 gaps=' + allGaps.join('/') + 'px');

    await send('Emulation.setDeviceMetricsOverride', { width: 320, height: 900, deviceScaleFactor: 1, mobile: true });
    await sleep(300);
    const overflow = await ev(`document.documentElement.scrollWidth - window.innerWidth`);
    if (overflow > 1) { console.error(`FAIL settings-layout: 320px horizontal overflow ${overflow}px`); process.exitCode = 1; }
    else console.log('PASS settings-layout: 320px no horizontal overflow');
  } catch (e) { console.error('ERROR settings-layout:', e.message); process.exitCode = 2; }
  finally { try { ws?.close(); } catch (_) {} child.kill(); }
})();
