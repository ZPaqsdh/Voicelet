const PORT = 9333;
const fs = require('fs');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  let pages;
  for (let i = 0; i < 50; i++) {
    try {
      pages = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      if (pages && pages.some((p) => p.title === 'Voicelet Preview')) break;
    } catch (_) {}
    await sleep(300);
  }
  const page = pages && pages.find((p) => p.title === 'Voicelet Preview');
  if (!page) throw new Error('no preview page');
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
  await sleep(600);

  const measureExpr = `(() => {
    const canvas=document.createElement('canvas').getContext('2d');
    const q=(s)=>document.querySelector(s);
    const vis=(el)=>{ if(!el)return false; const cs=getComputedStyle(el); return cs.display!=='none' && cs.visibility!=='hidden' && +cs.opacity!==0; };
    const ink=(el)=>{
      if(!el)return null;
      const cs=getComputedStyle(el);
      const fs=parseFloat(cs.fontSize)||13;
      const lh=parseFloat(cs.lineHeight)||fs*1.5;
      const range=document.createRange(); range.selectNodeContents(el);
      const rects=[...range.getClientRects()].filter(r=>r.width>0&&r.height>0);
      if(!rects.length)return null;
      const r=rects[0];
      canvas.font=cs.fontStyle+' '+cs.fontWeight+' '+cs.fontSize+' '+cs.fontFamily;
      let m; try{m=canvas.measureText('国');}catch(_){m=null;}
      let cy=r.top+r.height/2;
      if(m&&m.actualBoundingBoxAscent!=null){
        const fa=m.fontBoundingBoxAscent!=null?m.fontBoundingBoxAscent:m.actualBoundingBoxAscent;
        const fd=m.fontBoundingBoxDescent!=null?m.fontBoundingBoxDescent:m.actualBoundingBoxDescent;
        const baseline=r.top+(lh-(fa+fd))/2+fa;
        cy=baseline-(m.actualBoundingBoxAscent-m.actualBoundingBoxDescent)/2;
      }
      return {top:+r.top.toFixed(2),left:+r.left.toFixed(2),h:+r.height.toFixed(2),cy:+cy.toFixed(2),fs};
    };
    const center=(el)=>{ if(!el)return null; const r=el.getBoundingClientRect(); return +((r.top+r.height/2)).toFixed(2); };
    const card=q('.card'), txt=q('.txt'), meta=q('.meta');
    const textEl=(txt&&txt.textContent.trim())?txt:meta;
    const ti=ink(textEl);
    const inds=[q('.rec-shape'),q('.rec-ring'),q('.check'),q('.x')].filter(vis);
    const ind=inds[0]||null;
    const out={ state:card.dataset.state, cardClass:card.className, metaLine:getComputedStyle(meta).lineHeight, textEl:textEl===txt?'txt':'meta', text:ti, indicators:[] };
    inds.forEach(el=>{out.indicators.push({cls:el.className.baseVal!==undefined?el.className.baseVal:el.className, cy:center(el), w:+el.getBoundingClientRect().width.toFixed(2), h:+el.getBoundingClientRect().height.toFixed(2)});});
    if(ind&&ti){const target=textEl===meta?(ti.top+ti.h/2):ti.cy; out.active={cls:ind.className.baseVal!==undefined?ind.className.baseVal:ind.className, cy:center(ind), target:+target.toFixed(2), delta:+(center(ind)-target).toFixed(2)};}
    const ring=q('.rec-ring'), shape=q('.rec-shape');
    if(vis(ring)&&shape){out.ringVsShape=+(center(ring)-center(shape)).toFixed(2);}
    return JSON.stringify(out);
  })()`;

  const states = [
    ['armed', `__pvArm({msg:'正在听…',theme:'light'})`],
    ['listening', `__pvArm({msg:'正在听…',theme:'light'}); setTimeout(()=>__pvPartial('你好，世界'),10)`],
    ['finalizing', `__pvArm({msg:'正在听…',theme:'light'}); setTimeout(()=>__pvPartial('你好，世界'),10); setTimeout(()=>__pvFinalizing('识别中…'),30)`],
    ['correcting', `__pvFinal({text:'你好，世界。今天天气不错。',hot:[],weak:[]})`],
    ['done', `__pvArm({msg:'正在听…',theme:'light'}); setTimeout(()=>__pvSend('float'),10)`],
    ['error', `__pvError('识别超时（30秒）· 已停止，未上屏')`],
  ];
  const results = [];
  for (const [name, expr] of states) {
    await send('Runtime.evaluate', { expression: expr });
    await sleep(name === 'done' ? 800 : 180);
    const r = await send('Runtime.evaluate', { expression: measureExpr, returnByValue: true });
    const data = JSON.parse(r.result.value);
    data.name = name;
    data.ok = data.active && Math.abs(data.active.delta) <= 1.0 && (data.ringVsShape == null || Math.abs(data.ringVsShape) <= 0.5);
    results.push(data);
    const shot = await send('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(`D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/preview-${name}.png`, Buffer.from(shot.data, 'base64'));
    console.log(name, JSON.stringify(data));
  }
  const failed = results.filter((x) => !x.ok);
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-visual-alignment/alignment-preview.json', JSON.stringify({ results, failed: failed.map((x) => x.name) }, null, 2));
  console.log('PREVIEW', results.length, 'FAILED', failed.length);
  ws.close();
  process.exit(failed.length ? 1 : 0);
})().catch((e) => { console.error('ERR', String(e)); process.exit(1); });
