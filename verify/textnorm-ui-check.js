const fs = require('fs');
const PORT = process.env.CDP_PORT || '9260';
const CONFIG = process.env.UX_CONFIG || 'D:/AAA/APP/Voicelet/_tmp/verify-stage/config.json';
const OUT = process.env.UX_OUT || 'D:/AAA/APP/Voicelet/docs/evidence/2026-11-24-punctuation-speed';

(async () => {
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  let targets;
  for (let i = 0; i < 60; i++) {
    try { targets = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); break; } catch (e) { await sleep(250); }
  }
  if (!targets) throw new Error('no CDP targets');
  const t = targets.find(x => x.title === 'Voicelet') || targets.find(x => x.type === 'page');
  if (!t) throw new Error('main target not found: ' + targets.map(x => x.title).join('|'));
  const ws = new WebSocket(t.webSocketDebuggerUrl);
  let id = 0; const pend = new Map();
  const send = (m, p) => new Promise(res => { const mid = ++id; pend.set(mid, res); ws.send(JSON.stringify({ id: mid, method: m, params: p || {} })); });
  ws.onmessage = ev => { const m = JSON.parse(ev.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m.result); pend.delete(m.id); } };
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; setTimeout(rej, 3000); });
  await send('Runtime.enable');
  await send('Page.enable');
  const ev = async expr => {
    const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.text || JSON.stringify(r.exceptionDetails));
    return r.result ? r.result.value : null;
  };
  const state = async () => JSON.parse(await ev(`(async function(){
    var nav=document.querySelector('.navitem[data-page="p-set"]');
    if(nav) nav.click();
    await new Promise(function(r){setTimeout(r,300)});
    var a=document.querySelector('#sw-autopunc'), b=document.querySelector('#sw-arabnum');
    var sp=document.querySelector('#speed'), sl=document.querySelector('#speed-label');
    var outClip=document.querySelector('#out-clip');
    return JSON.stringify({
      auto: a?!!a.checked:null,
      arabic: b?!!b.checked:null,
      found: !!a && !!b,
      puncExists: !!document.querySelector('#sw-punc'),
      autoLabel: a && a.closest('.row') ? (a.closest('.row').querySelector('.lbl')||{}).textContent||'' : '',
      speedDisabled: sp?!!sp.disabled:null,
      speedLabel: sl?sl.textContent:'',
      speedOptions: sp?Array.prototype.map.call(sp.options,function(o){return o.textContent;}):[],
      outClip: outClip?!!outClip.checked:null,
      innerWidth: innerWidth,
      scrollWidth: document.documentElement.scrollWidth
    });
  })()`));

  const before = await state();
  await ev(`(function(){var a=document.querySelector('#sw-autopunc'); if(a&&a.checked)a.click(); var b=document.querySelector('#sw-arabnum'); if(b&&b.checked)b.click(); return true;})()`);
  await sleep(800);
  const afterOff = await state();
  const cfgOff = JSON.parse(fs.readFileSync(CONFIG, 'utf8'));
  const savedOff = { auto: cfgOff.settings.auto_punc, arabic: cfgOff.settings.arabic_num };
  await ev(`(function(){var a=document.querySelector('#sw-autopunc'); if(a&&!a.checked)a.click(); var b=document.querySelector('#sw-arabnum'); if(b&&!b.checked)b.click(); return true;})()`);
  await sleep(800);
  const afterOn = await state();
  const cfgOn = JSON.parse(fs.readFileSync(CONFIG, 'utf8'));
  const savedOn = { auto: cfgOn.settings.auto_punc, arabic: cfgOn.settings.arabic_num };

  // 输出方式=剪贴板：速度必须禁用并明确提示；切回直输必须恢复。
  await ev(`(function(){var r=document.querySelector('#out-clip'); if(r&&!r.checked) r.click(); return true;})()`);
  await sleep(600);
  const clipState = await state();
  await ev(`(function(){var r=document.querySelector('#out-type'); if(r&&!r.checked) r.click(); return true;})()`);
  await sleep(600);
  const typeState = await state();

  // 保存 speed=slow 并回读 config。
  await ev(`(function(){var sp=document.querySelector('#speed'); if(sp){sp.value='slow'; sp.dispatchEvent(new Event('change',{bubbles:true}));} return true;})()`);
  await sleep(800);
  const cfgSpeed = JSON.parse(fs.readFileSync(CONFIG, 'utf8'));

  // 320px 视口（若 WebView 支持 Emulation）
  let narrow = null;
  try {
    await send('Emulation.setDeviceMetricsOverride', { width: 320, height: 800, deviceScaleFactor: 1, mobile: false });
    await sleep(300);
    narrow = JSON.parse(await ev(`JSON.stringify({innerWidth:innerWidth,scrollWidth:document.documentElement.scrollWidth})`));
    await send('Emulation.clearDeviceMetricsOverride');
  } catch (e) { narrow = { error: String(e) }; }

  await ev(`(function(){var e=document.querySelector('#sw-autopunc'); if(e)e.scrollIntoView({block:'center'}); return true;})()`);
  await sleep(300);
  const shot = await send('Page.captureScreenshot', { format: 'png' });
  if (shot && shot.data) fs.writeFileSync(OUT + '/settings-textnorm.png', Buffer.from(shot.data, 'base64'));
  const checks = {
    puncRemoved: before.puncExists === false,
    autoLabel: /断句/.test(before.autoLabel),
    speedOptionsHaveRates: before.speedOptions.length === 3 && before.speedOptions.every(x => /字\/秒/.test(x)),
    clipDisablesSpeed: clipState.speedDisabled === true && /剪贴板/.test(clipState.speedLabel),
    typeEnablesSpeed: typeState.speedDisabled === false && typeState.speedLabel === '打字速度',
    speedSaved: cfgSpeed.settings.speed === 'slow',
    narrowFits: narrow && !narrow.error && narrow.scrollWidth <= narrow.innerWidth
  };
  const result = { before, afterOff, savedOff, afterOn, savedOn, clipState, typeState, cfgSpeed: cfgSpeed.settings.speed, checks, narrow, target: t.title };
  fs.writeFileSync(OUT + '/ui-settings.json', JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result, null, 2));
  const failed = Object.keys(checks).filter(k => !checks[k]);
  if (failed.length) { console.error('UI_CHECK_FAILED ' + failed.join(',')); process.exit(1); }
  console.log('UI_CHECK_PASS');
  ws.close(); process.exit(0);
})().catch(e => { console.error('UI_ERR', e && e.stack || String(e)); process.exit(1); });
