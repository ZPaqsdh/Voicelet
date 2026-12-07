const { spawn, execFileSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const STAGE = path.join(ROOT, '_tmp/verify-stage');
const EXE = path.join(STAGE, 'voicelet.exe');
const OUT = path.join(ROOT, '_tmp/numeric-gate.json');
const PORT = 9353;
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
  execFileSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(ROOT, 'verify/_stage-voicelet.ps1')], { stdio: 'pipe' });
  const cfgPath = path.join(STAGE, 'config.json');
  const cfg = JSON.parse(fs.readFileSync(cfgPath, 'utf8'));
  cfg.onboarded = true;
  cfg.settings.desktop_preview = false;
  cfg.settings.desktop_bar = false;
  cfg.settings.out = 'clip';
  fs.writeFileSync(cfgPath, JSON.stringify(cfg, null, 2));

  const child = spawn(EXE, [], {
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
        page = targets.find((t) => t.type === 'page' && t.title === 'Voicelet');
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('Voicelet main target not found');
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
      if (await ev(`typeof send==='function' && !!document.querySelector('#heldbar')`)) break;
      await sleep(100);
    }
    await sleep(500);
    const result = JSON.parse(await ev(`(() => {
      var out={};
      S.onboarded=true; S.downloaded.sensevoice=true;
      bindSettings();
      out.holdNumChecked=document.getElementById('sw-hold-num').checked;
      out.holdShort=document.getElementById('hold-short').value;
      window.__cap=[]; window.send=function(o){window.__cap.push(o); return true;};
      window.__realResult({ts:'12:00:00',date:'2026-12-07',dur:1.2,engine:'SenseVoice',device:'CABLE',ms:800,text:'123456',fix:0,held:true,reason:'纯数字'},{mode:'held',chars:0});
      out.banners=document.querySelectorAll('#heldbar .learn-banner').length;
      out.bannerText=document.querySelector('#heldbar .learn-banner')?document.querySelector('#heldbar .learn-banner').textContent:'';
      var ok=document.querySelector('#heldbar .learn-banner .btn'); if(ok)ok.click();
      out.confirmSent=window.__cap.some(function(x){return x.cmd==='confirmHeld'&&x.text==='123456';});
      out.bannersAfterConfirm=document.querySelectorAll('#heldbar .learn-banner').length;
      window.__realResult({ts:'12:00:01',date:'2026-12-07',dur:1.2,engine:'SenseVoice',device:'CABLE',ms:800,text:'#@$',fix:0,held:true,reason:'纯符号'},{mode:'held',chars:0});
      var btns=document.querySelectorAll('#heldbar .learn-banner .btn');
      if(btns.length>=3)btns[2].click();
      out.bannersAfterDiscard=document.querySelectorAll('#heldbar .learn-banner').length;
      out.historyCount=S.history.length;
      return JSON.stringify(out);
    })()`));
    const ok = result.holdNumChecked === true && result.holdShort === '2' &&
      result.banners === 1 && /待确认/.test(result.bannerText) &&
      result.confirmSent === true && result.bannersAfterConfirm === 0 &&
      result.bannersAfterDiscard === 0;
    result.ok = ok;
    fs.writeFileSync(OUT, JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result, null, 2));
    if (!ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(800);
  }
})().catch((e) => { console.error('NUMERIC_GATE_ERR', e && e.stack || String(e)); process.exit(1); });
