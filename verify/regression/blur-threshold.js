// 回归：BUG-121 预览框 blur 阈值（只数字母/数字/汉字，>5 才 blur）、停字 500ms 自动清 blur、终稿无 blur。
// 用法：node verify/regression/blur-threshold.js（需要本机 Edge；无 Edge 退出 2）
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const ROOT = path.resolve(__dirname, '..', '..');
const EDGE = process.env.EDGE_PATH || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const PORT = Number(process.env.BLUR_CHECK_PORT || 9412);
const PROFILE = path.join(ROOT, '_tmp', 'regression-blur-profile');
const PAGE = 'file:///' + path.join(ROOT, 'app/ui/preview.html').replace(/\\/g, '/');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  if (!fs.existsSync(EDGE)) { console.error('SKIP: Edge not found'); process.exit(2); }
  const child = spawn(EDGE, ['--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
    `--remote-debugging-port=${PORT}`, `--user-data-dir=${PROFILE}`, PAGE], { windowsHide: true });
  let ws; let failed = 0;
  try {
    let page;
    for (let i = 0; i < 100; i++) {
      try { const t = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); page = t.find((x) => x.type === 'page' && x.title === 'Voicelet Preview'); if (page) break; } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('no page');
    ws = new WebSocket(page.webSocketDebuggerUrl);
    let id = 0; const pending = new Map();
    await new Promise((res) => { ws.onopen = res; });
    ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
    const send = (method, params = {}) => new Promise((res) => { const mid = ++id; pending.set(mid, res); ws.send(JSON.stringify({ id: mid, method, params })); });
    await send('Runtime.enable');
    const ev = async (expr) => (await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true })).result?.result?.value;
    for (let i = 0; i < 100; i++) { if (await ev(`typeof window.__pvArm==='function'&&typeof window.PVStream==='object'`)) break; await sleep(100); }
    const stats = async () => JSON.parse(await ev(`JSON.stringify({blur:[...document.querySelectorAll('#txt .pv-tail-blur')].map(e=>e.textContent).join(''),n:document.querySelectorAll('#txt .pv-tail-blur').length})`));
    const expect = async (label, text, n, blur) => {
      const s = await stats();
      const ok = s.n === n && s.blur === blur;
      console.log(`${ok ? 'PASS' : 'FAIL'} ${label}: n=${s.n} blur=${JSON.stringify(s.blur)} expect n=${n} blur=${JSON.stringify(blur)}`);
      if (!ok) failed++;
    };
    await ev(`window.__pvArm({}); window.__pvPartial('你好啊',[]); true`); await sleep(200); await expect('short-3', '你好啊', 0, '');
    await ev(`window.__pvPartial('1两，2两。',[]); true`); await sleep(200); await expect('punct-not-counted', '1两，2两。', 0, '');
    await ev(`window.__pvPartial('23个字。',[]); true`); await sleep(200); await expect('23gezi-punct', '23个字。', 0, '');
    await ev(`window.__pvPartial('一二三四五六。',[]); true`); await sleep(200); await expect('six-plus-punct', '一二三四五六。', 2, '五六');
    await ev(`window.__pvPartial('一二三四五。',[]); true`); await sleep(200); await expect('five-plus-punct', '一二三四五。', 0, '');
    await ev(`window.__pvPartial('一二三四五六',[]); true`); await sleep(200); await expect('six-immediate', '一二三四五六', 2, '五六');
    await sleep(700); await expect('six-settled', '一二三四五六', 0, '');
    await ev(`window.__pvPartial('一二三四五六七',[]); true`); await sleep(200); await expect('new-char-again', '一二三四五六七', 2, '六七');
    await ev(`window.__pvFinal({text:'一二三四五六七',hot:[],weak:[]}); true`); await sleep(700); await expect('final-no-blur', '', 0, '');
  } catch (e) { console.error('ERROR blur-threshold:', e.message); process.exitCode = 2; }
  finally { try { ws?.close(); } catch (_) {} child.kill(); }
  if (process.exitCode === undefined && failed) process.exitCode = 1;
  if (process.exitCode === undefined) console.log('PASS blur-threshold regression');
})();
