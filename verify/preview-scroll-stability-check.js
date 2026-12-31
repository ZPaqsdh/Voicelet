// BUG-128 回归：预览框“整排字一起抖、时有时无”。
// 根因：滚动到底部用了 scrollTop = scrollHeight；末尾 3 字抖动 transform 会把可滚动区域临时撑大 ~1px，
// 滚动位置被夹得 0↔1 来回跳，整段旧字跟着上下抖。修复后：滚动只按行号定位 + 底部留 6px 余量，
// 旧字（非加粗/未进入尾部窗口）位置必须完全不动，只有末尾最新 3 字在抖、5 字加粗。
// 用法：node verify/preview-scroll-stability-check.js
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const OUT = process.env.PREVIEW_SCROLL_OUT || path.join(ROOT, '_tmp/preview-scroll-stability');
const PORT = Number(process.env.PREVIEW_SCROLL_PORT || 9366);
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

const chars = (s) => Array.from(s);
const visible = (s) => chars(s).filter((c) => /[\p{L}\p{N}]/u.test(c));
const expectTail = (s, n) => visible(s).slice(-n).join('');

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  let child, ws;
  try {
    child = spawn(EDGE, [
      '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
      `--remote-debugging-port=${PORT}`, `--user-data-dir=${path.join(OUT, 'profile')}`, 'about:blank',
    ], { windowsHide: true });
    let page;
    for (let i = 0; i < 100; i++) {
      try {
        const targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
        page = targets.find((t) => t.type === 'page');
        if (page) break;
      } catch (_) {}
      await sleep(100);
    }
    if (!page) throw new Error('edge page not found');
    const cdp = await connect(page.webSocketDebuggerUrl);
    ws = cdp.ws;
    await cdp.send('Runtime.enable');
    await cdp.send('Page.enable');
    await cdp.send('Page.addScriptToEvaluateOnNewDocument', {
      source: `window.__sent=[];window.ipc={postMessage:function(s){try{window.__sent.push(JSON.parse(s));}catch(e){}}};`,
    });
    const ev = async (expr) => {
      const r = await cdp.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
      return r.result ? r.result.value : null;
    };

    const load = async (dsf) => {
      await cdp.send('Emulation.setDeviceMetricsOverride', { width: 520, height: 120, deviceScaleFactor: dsf, mobile: false });
      await cdp.send('Page.navigate', { url: 'file:///D:/AAA/APP/Voicelet/app/ui/preview.html' });
      for (let i = 0; i < 80; i++) {
        if (await ev(`typeof window.__pvArm === 'function' && typeof window.__pvPartial === 'function'`)) break;
        await sleep(100);
      }
      await ev(`
        window.__pvProbe = function() {
          var tw = document.getElementById('txtWindow'), tx = document.getElementById('txt');
          var lineH = parseFloat(getComputedStyle(tx).lineHeight) || 22.275;
          var words = Array.prototype.slice.call(document.querySelectorAll('.pv-w'));
          var now = performance.now();
          if (!window.__born) window.__born = new WeakMap();
          words.forEach(function(w) { if (!window.__born.has(w)) window.__born.set(w, now); });
          var jitEls = words.filter(function(w) { return !!w.querySelector('.pv-jit'); });
          var boldEls = words.filter(function(w) { return w.classList.contains('pv-tail-bold'); });
          var winR = tw.getBoundingClientRect();
          var anchors = words.filter(function(w) {
            if (w.classList.contains('pv-tail-bold') || w.classList.contains('pv-tail-jit') || w.classList.contains('pv-tail-blur')) return false;
            var r = w.getBoundingClientRect();
            return r.top >= winR.top + 1 && r.bottom <= winR.bottom - 1;
          });
          var a = anchors[0] || null;
          var ar = a ? a.getBoundingClientRect() : null;
          var tw2 = tw.getBoundingClientRect();
          var inWin = words.filter(function(w) { var r = w.getBoundingClientRect(); return r.bottom > tw2.top && r.top < tw2.bottom; });
          var stale = document.getAnimations().filter(function(an) {
            if (an.playState !== 'running') return false;
            var t = an.effect && an.effect.target;
            if (!t || !t.closest) return false;
            var w = t.closest('.pv-w');
            if (!w) return false;
            // 刚出现不到 750ms 的字还在播入场（blur/opacity），允许；更早的字不许再有任何动画
            if (now - window.__born.get(w) <= 750) return false;
            return !w.classList.contains('pv-tail-bold') && !w.classList.contains('pv-tail-jit') && !w.classList.contains('pv-tail-blur');
          }).length;
          return {
            scrollTop: +tw.scrollTop.toFixed(2), scrollHeight: tw.scrollHeight, clientHeight: tw.clientHeight, h: tw.style.height,
            lines: Math.round((tx.getBoundingClientRect().height / lineH) * 100) / 100,
            anchorText: a ? a.textContent : null,
            anchorTop: ar ? +ar.top.toFixed(2) : null,
            anchorLeft: ar ? +ar.left.toFixed(2) : null,
            jitText: jitEls.map(function(w) { return w.textContent; }).join(''),
            jitCount: jitEls.length, boldCount: boldEls.length, wordCount: words.length,
            inWinFirst: inWin.length ? inWin[0].textContent : null,
            staleAnimCount: stale,
            rel: window.__probeT0 ? Math.round(performance.now() - window.__probeT0) : 0
          };
        };
        true;
      `);
    };
    const probe = async () => JSON.parse(await ev(`JSON.stringify(window.__pvProbe())`));
    const partial = async (text) => ev(`window.__pvPartial(${JSON.stringify(text)}, []); true`);
    const sample = async (ms, step = 20) =>
      JSON.parse(await ev(`(async function(){
        var out = []; var t0 = performance.now();
        while (performance.now() - t0 < ${ms}) { out.push(window.__pvProbe()); await new Promise(function(r){ setTimeout(r, ${step}); }); }
        out.push(window.__pvProbe()); return JSON.stringify(out);
      })()`));

    const failures = [];
    const fail = (msg) => failures.push(msg);
    const lineH = 22.275;

    for (const dsf of [1, 1.25, 1.5]) {
      await load(dsf);
      await ev(`__pvArm({msg:'在听了'}); __pvState('listening','在听了'); true`);
      await sleep(120);

      // —— A. 单行：静态观察 + 每次追加 1 字（旧版会 0↔1px 整行跳）——
      let a = '今天天气真不错，我们出去走走吧，顺便买点东西回来吃晚饭';
      await partial(a);
      await sleep(650);
      let base = await probe();
      let samples = await sample(700);
      const aDrift = samples.filter((s) => s.scrollTop !== base.scrollTop).length;
      if (aDrift) fail(`dsf${dsf} A 单行静止时 scrollTop 跳动 ${aDrift} 次`);
      if (samples.some((s) => s.anchorText !== base.anchorText || s.anchorTop !== base.anchorTop || s.anchorLeft !== base.anchorLeft))
        fail(`dsf${dsf} A 单行静止时旧字位置在动`);
      if (samples.some((s) => s.jitCount !== 3 || s.jitText !== expectTail(a, 3))) fail(`dsf${dsf} A 单行 jitter 不是末尾 3 字`);
      if (samples.some((s) => s.boldCount !== Math.min(5, visible(a).length))) fail(`dsf${dsf} A 单行加粗不是末尾 5 字`);
      for (let k = 0; k < 6; k++) {
        a += '啊';
        // 从点下更新那一刻起 8ms 一帧连续采样：整行跳 1px 这种瞬时抖动必须能抓到（旧版就是这样被抓住的）
        const st = JSON.parse(await ev(`(async function(){
          var out = []; window.__probeT0 = performance.now();
          window.__pvPartial(${JSON.stringify(a)}, []);
          while (performance.now() - window.__probeT0 < 380) { out.push(window.__pvProbe()); await new Promise(function(r){ setTimeout(r, 8); }); }
          out.push(window.__pvProbe()); return JSON.stringify(out);
        })()`));
        if (st.some((s) => s.scrollTop !== 0)) fail(`dsf${dsf} A 单行追加后 scrollTop 非 0：${JSON.stringify([...new Set(st.map((x) => x.scrollTop))])}`);
        if (st.some((s) => s.jitCount !== 3 || s.jitText !== expectTail(a, 3))) fail(`dsf${dsf} A 单行追加后 jitter 不对`);
        if (st.some((s) => s.boldCount !== Math.min(5, visible(a).length))) fail(`dsf${dsf} A 单行追加后加粗不是末尾 5 字`);
        if (st.some((s) => s.staleAnimCount > 0)) fail(`dsf${dsf} A 单行追加后旧字上有动画 ${st.find((x) => x.staleAnimCount > 0).staleAnimCount} 个`);
        if (st.some((s) => s.anchorText !== base.anchorText || s.anchorTop !== base.anchorTop || s.anchorLeft !== base.anchorLeft))
          fail(`dsf${dsf} A 单行追加后旧字“${base.anchorText}”位置在动（${JSON.stringify([...new Set(st.map((x) => x.anchorTop + '/' + x.anchorLeft))])}）`);
      }

      // —— B. 4~5 行（滚动区）：旧版 scrollTop 会随 jitter 相位来回 1px；修复后只在换行时按行跳 ——
      await ev(`__pvState('armed',''); true`);
      await ev(`__pvArm({msg:'在听了'}); true`);
      let b = '今天天气真不错，我们出去走走吧，顺便买点东西回来吃晚饭，然后去公园散步，再回家看电影，最后睡觉，明天还要早起上班，晚上早点休息，记得把窗户关好，门锁好，垃圾带下去，顺便把快递取了，再给妈妈打个电话，告诉她我们周末回去看她。';
      await partial(b);
      await sleep(500);
      let bprev = await probe();
      if (bprev.lines < 4) fail(`dsf${dsf} B 测试文本没到 4 行（${bprev.lines}）`);
      const expectSt = (lines) => (lines > 3 ? Math.round((lines - 3) * lineH) : 0);
      if (Math.abs(bprev.scrollTop - expectSt(Math.round(bprev.lines))) > 0.75) fail(`dsf${dsf} B 初始 scrollTop=${bprev.scrollTop} 期望≈${expectSt(Math.round(bprev.lines))}`);
      let s2 = await sample(500);
      if (s2.some((s) => s.scrollTop !== bprev.scrollTop)) fail(`dsf${dsf} B 4 行静止时 scrollTop 在动`);
      if (s2.some((s) => s.anchorTop !== bprev.anchorTop || s.anchorText !== bprev.anchorText)) fail(`dsf${dsf} B 4 行静止时可见旧字位置在动`);
      if (s2.some((s) => s.jitCount !== 3 || s.jitText !== expectTail(b, 3))) fail(`dsf${dsf} B 4 行 jitter 不是末尾 3 字`);
      let prevStable = bprev;
      for (let k = 0; k < 26; k++) {
        b += ['啊', '，', '好', '的'][k % 4];
        // 从更新那一刻起连续采样 400ms：前 100ms 允许 reportHeight 的 50ms 延迟把高度/滚动按行落位，
        // 100ms 之后 scrollTop、行数、旧字锚点都必须完全稳定；抖动相位变化不许带得整排动
        const after = JSON.parse(await ev(`(async function(){
          var out = []; window.__probeT0 = performance.now();
          window.__pvPartial(${JSON.stringify(b)}, []);
          while (performance.now() - window.__probeT0 < 400) { out.push(window.__pvProbe()); await new Promise(function(r){ setTimeout(r, 8); }); }
          out.push(window.__pvProbe()); return JSON.stringify(out);
        })()`));
        for (const s of after) {
          if (s.jitCount !== 3 || s.jitText !== expectTail(b, 3)) fail(`dsf${dsf} B 追加中 jitter 不对（${s.jitText} vs ${expectTail(b, 3)}）`);
          if (s.boldCount !== Math.min(5, visible(b).length)) fail(`dsf${dsf} B 追加中加粗不是末尾 5 字`);
          if (s.staleAnimCount > 0) fail(`dsf${dsf} B 追加中旧字带入场动画`);
        }
        const stable = after.filter((s) => s.rel >= 100);
        if (!stable.length) { fail(`dsf${dsf} B 追加后没有稳定采样`); continue; }
        const f = stable[0];
        for (const s of stable) {
          const want = expectSt(Math.round(s.lines));
          if (Math.abs(s.scrollTop - want) > 0.75) fail(`dsf${dsf} B 追加中 scrollTop=${s.scrollTop} 期望≈${want}（lines=${s.lines}）`);
          if (Math.abs(s.lines - f.lines) > 0.01) fail(`dsf${dsf} B 追加 100ms 后行数还在变（${f.lines}→${s.lines}）`);
          if (s.scrollTop !== f.scrollTop) fail(`dsf${dsf} B 追加 100ms 后 scrollTop 自己跳：${f.scrollTop}→${s.scrollTop}`);
          if (s.anchorText !== f.anchorText || s.anchorTop !== f.anchorTop || s.anchorLeft !== f.anchorLeft)
            fail(`dsf${dsf} B 追加 100ms 后旧字锚点在动（${f.anchorText}@${f.anchorTop}/${f.anchorLeft} → ${s.anchorText}@${s.anchorTop}/${s.anchorLeft}）`);
        }
        // 与上一次更新相比：没换行 → scrollTop 与旧字位置必须完全不变
        if (Math.abs(f.lines - prevStable.lines) <= 0.01) {
          if (f.scrollTop !== prevStable.scrollTop) fail(`dsf${dsf} B 未换行但 scrollTop 变了（${prevStable.scrollTop}→${f.scrollTop}）`);
          if (f.anchorText !== prevStable.anchorText || f.anchorTop !== prevStable.anchorTop || f.anchorLeft !== prevStable.anchorLeft)
            fail(`dsf${dsf} B 未换行但旧字位置变了（${prevStable.anchorText}@${prevStable.anchorTop}/${prevStable.anchorLeft} → ${f.anchorText}@${f.anchorTop}/${f.anchorLeft}）`);
        }
        prevStable = f;
      }
      let bAfter = await probe();
      if (bAfter.lines < 5) fail(`dsf${dsf} B 追加后没到 5 行（${bAfter.lines}）`);

      // —— C. 终稿（.sw 旧 DOM 切换）：高度/滚动稳定 ——
      await ev(`window.__pvFinal(${JSON.stringify({ text: b + '。', hot: [[0, 2]], weak: [[3, 5]] })})`);
      await sleep(450);
      const f1 = await probe();
      const f2 = await sample(400);
      if (f2.some((s) => s.scrollTop !== f1.scrollTop)) fail(`dsf${dsf} C 终稿 scrollTop 在动`);
      if (Math.abs(f1.scrollTop - expectSt(Math.round(f1.lines))) > 0.75) fail(`dsf${dsf} C 终稿 scrollTop=${f1.scrollTop} 期望≈${expectSt(Math.round(f1.lines))}`);
      if (f2.some((s) => s.anchorTop !== f1.anchorTop && s.anchorText === f1.anchorText)) fail(`dsf${dsf} C 终稿旧字位置在动`);
    }
    const ok = failures.length === 0;
    fs.writeFileSync(path.join(OUT, 'result.json'), JSON.stringify({ ok, failures }, null, 2));
    console.log(JSON.stringify({ ok, checked: ['单行静止/追加', '4-5行滚动静止/追加', '终稿', 'DSF 1 / 1.25 / 1.5'], failures: failures.slice(0, 20), failureCount: failures.length }, null, 2));
    if (!ok) process.exitCode = 1;
  } finally {
    try { if (ws) ws.close(); } catch (_) {}
    try { if (child) child.kill(); } catch (_) {}
    await sleep(400);
  }
})().catch((e) => { console.error('PREVIEW_SCROLL_STABILITY_ERR', (e && e.stack) || String(e)); process.exit(1); });
