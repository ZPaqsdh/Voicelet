const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const OUT = path.join(ROOT, 'docs/evidence/2026-12-08-history-learning');
const PORT = 9378;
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
    '--headless=new',
    '--disable-gpu',
    '--no-first-run',
    '--no-default-browser-check',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${path.join(ROOT, '_tmp', 'learn-candidate-profile')}`,
    'file:///D:/AAA/APP/Voicelet/app/ui/index.html',
  ], { windowsHide: true });
  let ws;
  try {
    let page;
    for (let i = 0; i < 120; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page' && t.url.includes('index.html'));
        if (page) break;
      } catch (_) {}
      await sleep(120);
    }
    if (!page) throw new Error('index page target not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: `window.__sent=[];window.ipc={postMessage:function(s){window.__sent.push(JSON.parse(s));}};`,
    });
    await cdp.send('Page.reload');
    await sleep(600);
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };
    for (let i = 0; i < 60; i++) {
      if (await ev(`typeof diffCandidate==='function' && typeof addLearnedCandidate==='function' && typeof adoptCandidate==='function' && typeof cfgPayload==='function'`)) break;
      await sleep(100);
    }
    const result = JSON.parse(await ev(`(() => {
      const cases = {
        qwen: diffCandidate('qwen 很好', 'Qwen 很好'),
        qwem: diffCandidate('qwem 很好', 'Qwen 很好'),
        voicelet: diffCandidate('voicelet 输入', 'Voicelet 输入'),
        openai: diffCandidate('openai 发布', 'OpenAI 发布'),
        punct: diffCandidate('hello, world', 'hello world'),
        digits: diffCandidate('第1版', '第2版'),
        han: diffCandidate('前文很好', '千问很好'),
        long20: diffCandidate('abcdefghijklmnopqrst', 'Abcdefghijklmnopqrst'),
        long33: diffCandidate('abcdefghijklmnopqrstuvwxyz1234567', 'Abcdefghijklmnopqrstuvwxyz1234567')
      };
      S.candidates = [{ wrong: 'qwen', right: 'Qwen', count: 1 }];
      addLearnedCandidate({ wrong: 'QWEN', right: 'QWEN', count: 1 });
      const merge = { len: S.candidates.length, count: S.candidates[0].count, wrong: S.candidates[0].wrong, right: S.candidates[0].right };
      S.candidates = [{ wrong: 'openai', right: 'OpenAI', count: 1 }];
      S.hotwords = [];
      adoptCandidate(0);
      const ciAdopt = S.hotwords[0];
      S.candidates = [{ wrong: 'qwem', right: 'Qwen', count: 1 }];
      adoptCandidate(0);
      const nonCi = S.hotwords[1];
      const payload = cfgPayload();
      return JSON.stringify({ cases, merge, ciAdopt, nonCi, payloadCi: payload.hotwords[0].ci });
    })()`));

    const ok = result.cases.qwen && result.cases.qwen.wrong === 'qwen' && result.cases.qwen.right === 'Qwen' &&
      result.cases.qwem && result.cases.qwem.wrong === 'qwem' && result.cases.qwem.right === 'Qwen' &&
      result.cases.voicelet && result.cases.voicelet.wrong === 'voicelet' && result.cases.voicelet.right === 'Voicelet' &&
      result.cases.openai && result.cases.openai.wrong === 'openai' && result.cases.openai.right === 'OpenAI' &&
      result.cases.punct === null && result.cases.digits === null &&
      result.cases.han && result.cases.han.wrong === '前文' && result.cases.han.right === '千问' &&
      result.cases.long20 && result.cases.long20.wrong === 'abcdefghijklmnopqrst' && result.cases.long20.right === 'Abcdefghijklmnopqrst' &&
      result.cases.long33 === null &&
      result.merge.len === 1 && result.merge.count === 2 &&
      result.ciAdopt && result.ciAdopt.word === 'OpenAI' && result.ciAdopt.wrong === 'openai' && result.ciAdopt.ci === true &&
      result.nonCi && result.nonCi.ci === false && result.payloadCi === true;

    const output = { ok, ...result };
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify(output, null, 2));
    console.log(JSON.stringify(output, null, 2));
    if (!ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { child.kill(); } catch (_) {}
    await sleep(600);
  }
})().catch((e) => { console.error('LEARN_CANDIDATE_ERR', e && e.stack || String(e)); process.exit(1); });
