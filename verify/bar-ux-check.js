const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const sleep = ms => new Promise(r => setTimeout(r, ms));

const PORT = process.env.CDP_PORT || '9250';
const OUT = process.env.UX_OUT || 'D:/AAA/APP/Voicelet/docs/evidence/2026-11-23-bar-ux';
const KEY_PS = 'D:/AAA/APP/Voicelet/verify/bar-key-sender.ps1';
const TONE_PS = 'D:/AAA/APP/Voicelet/verify/tone-to-cable.ps1';
const TONE = process.env.UX_TONE === '1';
const HOLD_MS = +(process.env.UX_HOLD_MS || (TONE ? 2600 : 850));
const TONE_MS = +(process.env.UX_TONE_MS || 1000);
const PREFIX = process.env.UX_PREFIX || 'ux-before';

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const downFile = path.join(OUT, 'ux-key-down.txt');
  const upFile = path.join(OUT, 'ux-key-up.txt');
  const keyReadyFile = path.join(OUT, 'key-ready.txt');
  const keyGoFile = path.join(OUT, 'key-go.txt');
  const toneFile = path.join(OUT, 'tone-wall.txt');
  const toneReadyFile = path.join(OUT, 'tone-ready.txt');
  const toneGoFile = path.join(OUT, 'tone-go.txt');
  for (const f of [downFile, upFile, keyReadyFile, keyGoFile, toneFile, toneReadyFile, toneGoFile]) {
    try { fs.unlinkSync(f); } catch (_) {}
  }
  // 提前启动 PowerShell 进程并等 ready：避免 Add-Type 编译的 1~2s 把热键/测试音
  // 拖到采样窗口之后（之前就因此测不到 stop 和波形）。
  const keyProc = spawn('powershell.exe', ['-NoProfile','-ExecutionPolicy','Bypass','-File',KEY_PS,'-DownFile',downFile,'-UpFile',upFile,'-HoldMs',String(HOLD_MS),'-ReadyFile',keyReadyFile,'-GoFile',keyGoFile], { windowsHide: true, stdio: 'ignore' });
  const keyDone = new Promise(r => { if (keyProc.exitCode !== null) r(); else keyProc.on('exit', r); });
  if (TONE) {
    spawn('powershell.exe', ['-NoProfile','-ExecutionPolicy','Bypass','-File',TONE_PS,'-Ms',String(TONE_MS),'-TimeFile',toneFile,'-ReadyFile',toneReadyFile,'-GoFile',toneGoFile], { windowsHide: true, stdio: 'ignore' });
  }
  let targets;
  for (let i = 0; i < 60; i++) {
    try { targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); break; } catch (e) { await sleep(250); }
  }
  if (!targets) throw new Error('no CDP targets');
  const t = targets.find(x => x.title === 'Voicelet Bar') || targets.find(x => x.type === 'page' && x.url.includes('data:text/html'));
  if (!t) throw new Error('bar target not found: ' + targets.map(x => x.title).join('|'));
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  let id = 0; const pend = new Map();
  const send = (m, p) => new Promise(res => { const mid = ++id; pend.set(mid, res); ws.send(JSON.stringify({ id: mid, method: m, params: p || {} })); });
  ws.onmessage = ev => { const m = JSON.parse(ev.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m.result); pend.delete(m.id); } };
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; setTimeout(rej, 3000); });
  await send('Runtime.enable');
  const waitFile = async (f, ms) => {
    for (let i = 0; i < Math.floor(ms / 20); i++) {
      if (fs.existsSync(f)) return true;
      await sleep(20);
    }
    return false;
  };
  if (!(await waitFile(keyReadyFile, 15000))) throw new Error('key sender not ready');
  if (TONE && !(await waitFile(toneReadyFile, 15000))) throw new Error('tone helper not ready');
  const ev = async expr => {
    const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) return { __err: r.exceptionDetails.text || JSON.stringify(r.exceptionDetails) };
    return r.result ? r.result.value : null;
  };
  // 页面内采样：避免 CDP 高频轮询本身把渲染器拖慢
  const installed = await ev(`(function(){
    if(window.__uxSampler) return 'already';
    var toneMode=${TONE ? 'true' : 'false'};
    window.__uxSampler={samples:[],draws:0,drawTimes:[],raf:0,lv:[],stepWall:null,resetWall:null,masked:0,stepScheduled:false,done:false,startWall:performance.timeOrigin+performance.now()};
    var ux=window.__uxSampler;
    var cr=CanvasRenderingContext2D.prototype.clearRect;
    CanvasRenderingContext2D.prototype.clearRect=function(){ux.draws++;if(ux.drawTimes.length<2000)ux.drawTimes.push(performance.timeOrigin+performance.now());return cr.apply(this,arguments);};
    var lv=window.__lv;
    ux.origLv=lv;
    if(lv){
      // ux.hold 时屏蔽后端真实电平，做可重复的 0→1 阶跃测试
      window.__lv=function(v){
        var wall=performance.timeOrigin+performance.now();
        if(ux.hold){ux.masked++;return;}
        ux.lv.push({wall:wall,v:+v||0});
        if(ux.lv.length>2000)ux.lv.shift();
        return lv.apply(this,arguments);
      };
    }
    function sample(){
      if(ux.done)return;
      var b=document.getElementById('bar');
      var vn=document.getElementById('vn')||document.querySelector('.capsule');
      var cap=document.getElementById('cap');
      var cs=cap?getComputedStyle(cap):null;
      var sp=document.querySelector('.spin');
      var ssp=sp?getComputedStyle(sp):null;
      var d=document.querySelector('.disc');
      var sd=d?getComputedStyle(d):null;
      ux.samples.push({
        wall: performance.timeOrigin + performance.now(),
        st: (typeof st!=='undefined'?st:''),
        barClass: b?b.className:'',
        vnClass: vn?vn.className:'',
        capVis: cs?cs.visibility:'',
        capOp: cs?cs.opacity:'',
        spinDisp: ssp?ssp.display:'',
        discVis: sd?sd.visibility:'',
        discOp: sd?sd.opacity:'',
        draws: ux.draws,
        cur: (typeof cur!=='undefined'?cur:null),
        target: (typeof target!=='undefined'?target:null),
        hidden: document.hidden,
        vis: document.visibilityState
      });
      if(!toneMode && !ux.stepScheduled && typeof st!=='undefined' && st==='rec'){
        ux.stepScheduled=true;
        setTimeout(function(){
          ux.hold=true;
          ux.resetWall=performance.timeOrigin+performance.now();
          try{ if(ux.origLv) ux.origLv(0); }catch(e){}
          setTimeout(function(){
            ux.stepWall=performance.timeOrigin+performance.now();
            try{ if(ux.origLv) ux.origLv(1); }catch(e){}
            setTimeout(function(){ ux.hold=false; },220);
          },260);
        },250);
      }
    }
    ux.timer=setInterval(sample,10);
    function raf(){ux.raf++;if(!ux.done)requestAnimationFrame(raf);}
    requestAnimationFrame(raf);
    sample();
    setTimeout(function(){ux.done=true;clearInterval(ux.timer);},4300);
    return 'ok';
  })()`);
  if (installed !== 'ok' && installed !== 'already') throw new Error('sampler install failed: ' + JSON.stringify(installed));
  fs.writeFileSync(keyGoFile, 'go');
  let toneGoWall = null;
  if (TONE) {
    let downVal = null;
    for (let i = 0; i < 150; i++) {
      if (fs.existsSync(downFile)) { try { downVal = +fs.readFileSync(downFile, 'utf8'); } catch (_) {} if (downVal) break; }
      await sleep(20);
    }
    if (downVal) {
      const startAt = downVal + 400;
      if (Date.now() < startAt) await sleep(startAt - Date.now());
      toneGoWall = Date.now();
      fs.writeFileSync(toneGoFile, 'go');
    }
  }
  await keyDone;
  await sleep(TONE ? 2300 : 3600);
  const data = await ev(`(function(){
    var ux=window.__uxSampler;
    if(!ux) return null;
    return JSON.stringify({startWall:ux.startWall,draws:ux.draws,drawTimes:ux.drawTimes,raf:ux.raf,lv:ux.lv.slice(-200),stepWall:ux.stepWall,resetWall:ux.resetWall,masked:ux.masked,done:ux.done,samples:ux.samples});
  })()`);
  if (!data) throw new Error('sampler data missing');
  const page = JSON.parse(data);
  const down = fs.existsSync(downFile) ? +fs.readFileSync(downFile,'utf8') : null;
  const up = fs.existsSync(upFile) ? +fs.readFileSync(upFile,'utf8') : null;
  const samples = page.samples;
  const firstAfter = (pred, after) => { const s = samples.find(x => x.wall >= after && pred(x)); return s ? s.wall - after : null; };
  const recWall = down ? (samples.find(x => x.wall >= down && x.st === 'rec') || {}).wall : null;
  const recLatency = down && recWall ? recWall - down : null;
  const firstNonRec = up ? samples.find(x => x.wall >= up && x.st !== 'rec' && x.st !== '') : null;
  const stopLatency = up && firstNonRec ? firstNonRec.wall - up : null;
  const capHiddenLatency = firstNonRec ? firstAfter(x => x.capVis === 'hidden' || parseFloat(x.capOp || '1') < 0.05, firstNonRec.wall) : null;
  const capAt80 = firstNonRec ? (samples.find(x => x.wall >= firstNonRec.wall + 70) || null) : null;
  const discAt80 = firstNonRec ? (samples.find(x => x.wall >= firstNonRec.wall + 70) || null) : null;
  const afterStop150 = firstNonRec ? samples.find(x => x.wall >= firstNonRec.wall + 150) : null;
  const endDraws = samples.length ? samples[samples.length - 1].draws : null;
  const drawsAfterStop = (afterStop150 && endDraws != null) ? endDraws - afterStop150.draws : null;
  const afterStep = page.stepWall ? samples.filter(x => x.wall >= page.stepWall) : [];
  const levelSample = afterStep.find(x => x.cur != null && x.cur >= 0.8);
  const levelLatency = page.stepWall && levelSample ? levelSample.wall - page.stepWall : null;
  const recPushes = (down && up) ? page.lv.filter(x => x.wall >= down && x.wall <= up) : [];
  const pushGaps = [];
  for (let i = 1; i < recPushes.length; i++) pushGaps.push(recPushes[i].wall - recPushes[i - 1].wall);
  pushGaps.sort((a, b) => a - b);
  const pushP50 = pushGaps.length ? pushGaps[Math.floor(pushGaps.length / 2)] : null;
  const pushMaxGap = pushGaps.length ? pushGaps[pushGaps.length - 1] : null;
  const recDraws = (down && up) ? (page.drawTimes || []).filter(w => w >= down && w <= up) : [];
  const drawGaps = [];
  for (let i = 1; i < recDraws.length; i++) drawGaps.push(recDraws[i] - recDraws[i - 1]);
  drawGaps.sort((a, b) => a - b);
  const drawP50 = drawGaps.length ? drawGaps[Math.floor(drawGaps.length / 2)] : null;
  const drawP95 = drawGaps.length ? drawGaps[Math.min(drawGaps.length - 1, Math.floor(drawGaps.length * 0.95))] : null;
  const drawFps = recDraws.length > 1 ? (recDraws.length - 1) / ((recDraws[recDraws.length - 1] - recDraws[0]) / 1000) : null;
  let tone = null;
  if (TONE) {
    const toneWall = fs.existsSync(toneFile) ? +fs.readFileSync(toneFile, 'utf8') : null;
    const inWin = toneWall ? samples.filter(x => x.wall >= toneWall && x.wall <= toneWall + TONE_MS + 200) : [];
    const lvWin = toneWall ? page.lv.filter(x => x.wall >= toneWall && x.wall <= toneWall + TONE_MS + 200) : [];
    const maxCur = inWin.reduce((m, x) => Math.max(m, x.cur || 0), 0);
    const maxLevel = lvWin.reduce((m, x) => Math.max(m, x.v || 0), 0);
    const firstLoud = lvWin.find(x => x.v >= 0.05);
    const afterToneAt = toneWall ? toneWall + TONE_MS : null;
    const calm = afterToneAt ? samples.find(x => x.wall >= afterToneAt + 100 && (x.cur || 0) < 0.08) : null;
    tone = {
      toneWallMs: toneWall,
      toneGoWallMs: toneGoWall,
      toneLevelLatencyMs: firstLoud ? firstLoud.wall - toneWall : null,
      maxLevel,
      maxCur,
      decayAfterToneMs: calm && afterToneAt ? calm.wall - afterToneAt : null
    };
  }
  const duration = samples.length ? samples[samples.length-1].wall - samples[0].wall : 0;
  const rafRate = duration > 0 ? page.raf / (duration / 1000) : null;
  const sampleRate = duration > 0 ? samples.length / (duration / 1000) : null;
  const result = {
    port: PORT, targetTitle: t.title,
    keyDownUnixMs: down, keyUpUnixMs: up,
    recLatencyMs: recLatency, stopLatencyMs: stopLatency,
    capHiddenLatencyMs: capHiddenLatency,
    capAt80ms: capAt80 ? { visibility: capAt80.capVis, opacity: capAt80.capOp, st: capAt80.st, hidden: capAt80.hidden, vis: capAt80.vis } : null,
    discAt80ms: discAt80 ? { visibility: discAt80.discVis, opacity: discAt80.discOp, st: discAt80.st } : null,
    drawsAfterStop,
    levelStepLatencyMs: levelLatency,
    realLevelPushes: recPushes.length,
    realLevelPushP50Ms: pushP50,
    realLevelPushMaxGapMs: pushMaxGap,
    maskedLevelCalls: page.masked,
    drawP50Ms: drawP50,
    drawP95Ms: drawP95,
    drawFpsDuringRec: drawFps,
    tone,
    pageDraws: page.draws, rafCount: page.raf, rafFps: rafRate,
    sampleCount: samples.length, sampleRatePerSec: sampleRate,
    documentHidden: samples.some(x => x.hidden),
    firstSample: samples[0] || null,
    lastSample: samples[samples.length-1] || null,
    pass: {
      startedWithin100ms: recLatency != null && recLatency <= 100,
      stoppedWithin100ms: stopLatency != null && stopLatency <= 100,
      capHiddenWithin100ms: capHiddenLatency != null && capHiddenLatency <= 100,
      levelRespondsWithin50ms: TONE ? null : (levelLatency != null && levelLatency <= 50),
      noCapAt80ms: capAt80 ? (capAt80.capVis === 'hidden' || parseFloat(capAt80.capOp || '1') < 0.05) : false,
      discVisibleAt80ms: discAt80 ? (discAt80.discVis !== 'hidden' && parseFloat(discAt80.discOp || '0') > 0.05) : false,
      canvasStopped: drawsAfterStop != null && drawsAfterStop <= 1,
      drawP95Within20ms: drawP95 != null && drawP95 <= 20,
      realAudioVisible: tone ? tone.maxCur >= 0.25 : null,
      realAudioDecay: tone ? (tone.decayAfterToneMs != null && tone.decayAfterToneMs <= 500) : null
    },
    page
  };
  fs.writeFileSync(path.join(OUT, PREFIX + '.json'), JSON.stringify(result, null, 2), 'utf8');
  console.log(JSON.stringify({ ...result, page: undefined }, null, 2));
  ws.close(); process.exit(0);
})().catch(e => { console.error('UX_ERR', e && e.stack || String(e)); process.exit(1); });
