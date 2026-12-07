const fs = require('fs');
const PORT = process.env.CDP_PORT || '9261';
const OUT = process.env.UX_OUT || 'D:/AAA/APP/Voicelet/docs/evidence/2026-11-24-punctuation-speed';

(async () => {
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  let targets;
  for (let i = 0; i < 40; i++) {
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
  const state = JSON.parse(await ev(`(async function(){
    var nav=document.querySelector('.navitem[data-page="p-set"]');
    if(nav) nav.click();
    await new Promise(function(r){setTimeout(r,400)});
    var a=document.querySelector('#sw-autopunc'), sp=document.querySelector('#speed'), sl=document.querySelector('#speed-label');
    var outClip=document.querySelector('#out-clip');
    return JSON.stringify({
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
  await ev(`(function(){var e=document.querySelector('#sw-autopunc'); if(e)e.scrollIntoView({block:'center'}); return true;})()`);
  await sleep(300);
  const shot = await send('Page.captureScreenshot', { format: 'png' });
  if (shot && shot.data) fs.writeFileSync(OUT + '/prod-settings-punct-speed.png', Buffer.from(shot.data, 'base64'));
  const checks = {
    puncRemoved: state.puncExists === false,
    autoLabel: /断句/.test(state.autoLabel),
    speedOptionsHaveRates: state.speedOptions.length === 3 && state.speedOptions.every(x => /字\/秒/.test(x)),
    clipDisablesSpeed: state.outClip !== true || (state.speedDisabled === true && /剪贴板/.test(state.speedLabel)),
    narrowFits: state.scrollWidth <= state.innerWidth
  };
  const result = { target: t.title, state, checks };
  fs.writeFileSync(OUT + '/prod-ui-readonly.json', JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result, null, 2));
  const failed = Object.keys(checks).filter(k => !checks[k]);
  if (failed.length) { console.error('PROD_UI_FAILED ' + failed.join(',')); process.exit(1); }
  console.log('PROD_UI_PASS');
  ws.close(); process.exit(0);
})().catch(e => { console.error('PROD_UI_ERR', e && e.stack || String(e)); process.exit(1); });
