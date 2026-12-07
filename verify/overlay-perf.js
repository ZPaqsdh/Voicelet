const fs = require('fs');
const PORT = process.env.CDP_PORT || '9240';
const KIND = process.env.PERF_KIND || 'bar';
const OUT = process.env.PERF_OUT || '';
const DURATION = +(process.env.PERF_MS || 2600);
const sleep = ms => new Promise(r => setTimeout(r, ms));

(async () => {
  let targets;
  for (let i = 0; i < 60; i++) {
    try { targets = await (await fetch('http://127.0.0.1:' + PORT + '/json')).json(); break; } catch (e) { await sleep(250); }
  }
  if (!targets) throw new Error('no CDP targets');
  let chosen = null;
  for (const t of targets) {
    if (t.type !== 'page') continue;
    const ws = new WebSocket(t.webSocketDebuggerUrl);
    let id = 0; const pend = new Map();
    const send = (m, p) => new Promise(res => { const mid = ++id; pend.set(mid, res); ws.send(JSON.stringify({ id: mid, method: m, params: p || {} })); });
    ws.onmessage = ev => { const m = JSON.parse(ev.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m.result); pend.delete(m.id); } };
    try {
      await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; setTimeout(rej, 800); });
      const r = await send('Runtime.evaluate', { expression: `document.querySelector('.vn')?'bar':(document.querySelector('.card')?'stream':(document.querySelector('#streamcard')?'main':'other'))`, returnByValue: true });
      const kind = r.result && r.result.value;
      if (kind === KIND) { chosen = { t, ws, send }; break; }
      ws.close();
    } catch (e) { try { ws.close(); } catch (_) {} }
  }
  if (!chosen) throw new Error('target kind not found: ' + KIND + ' in ' + targets.map(x => x.title).join('|'));
  const { send } = chosen;
  await send('Runtime.enable');
  let result;
  if (KIND === 'bar') {
    await send('Runtime.evaluate', { expression: `(function(){
      window.__bp={fit:0,draw:0,times:[]};
      var d=Object.getOwnPropertyDescriptor(HTMLCanvasElement.prototype,'width');
      Object.defineProperty(HTMLCanvasElement.prototype,'width',{configurable:true,get:d.get,set:function(v){window.__bp.fit++;return d.set.call(this,v);}});
      var cr=CanvasRenderingContext2D.prototype.clearRect;
      CanvasRenderingContext2D.prototype.clearRect=function(){window.__bp.draw++;window.__bp.times.push(performance.now());return cr.apply(this,arguments);};
      return true;
    })()`, returnByValue: true });
    await sleep(DURATION);
    const r = await send('Runtime.evaluate', { expression: `(function(){var ts=window.__bp.times.slice(-120);var ds=[];for(var i=1;i<ts.length;i++)ds.push(ts[i]-ts[i-1]);ds.sort(function(a,b){return a-b});function q(p){return ds.length?ds[Math.min(ds.length-1,Math.floor(ds.length*p))]:null}return JSON.stringify({fit:window.__bp.fit,draw:window.__bp.draw,drawFrames:ds.length,p50:q(.5),p95:q(.95),max:ds.length?ds[ds.length-1]:null});})()`, returnByValue: true });
    result = JSON.parse(r.result.value);
  } else {
    const expr = `(async function(){
      var p={querySw:0,scrollReads:0,filterMax:0,filterEnd:0,spans:0};
      var qa=Element.prototype.querySelectorAll;
      Element.prototype.querySelectorAll=function(sel){ if(String(sel).indexOf('.sw')>=0) p.querySw++; return qa.apply(this,arguments); };
      var qd=Document.prototype.querySelectorAll;
      Document.prototype.querySelectorAll=function(sel){ if(String(sel).indexOf('.sw')>=0) p.querySw++; return qd.apply(this,arguments); };
      var sd=Object.getOwnPropertyDescriptor(Element.prototype,'scrollHeight');
      try{Object.defineProperty(Element.prototype,'scrollHeight',{configurable:true,get:function(){p.scrollReads++;return sd.get.call(this)}});}catch(e){}
      var frames=[]; var run=true;
      function raf(t){frames.push(t); if(run) requestAnimationFrame(raf)} requestAnimationFrame(raf);
      var text='这是性能测试文本，含中文、English和标点符号。'.repeat(5);
      window.__streamStart(text);
      var total=STREAM.total;
      var iv=setInterval(function(){var n=0;var els=document.getElementsByClassName('sw');for(var k=0;k<els.length;k++){if(getComputedStyle(els[k]).filter!=='none')n++;}if(n>p.filterMax)p.filterMax=n;},60);
      for(var i=1;i<=total;i++){ window.__streamProgress(i,total); await new Promise(function(r){setTimeout(r,18)}); }
      window.__streamEnd(true);
      await new Promise(function(r){setTimeout(r,600)});
      clearInterval(iv); run=false;
      var ends=document.getElementsByClassName('sw');
      p.spans=ends.length;
      for(var e=0;e<ends.length;e++){if(getComputedStyle(ends[e]).filter!=='none')p.filterEnd++;}
      var ds=[]; for(var j=1;j<frames.length;j++)ds.push(frames[j]-frames[j-1]); ds.sort(function(a,b){return a-b});
      function q(x){return ds.length?ds[Math.min(ds.length-1,Math.floor(ds.length*x))]:null}
      p.frameP50=q(.5);p.frameP95=q(.95);p.frames=ds.length;p.total=total;
      return JSON.stringify(p);
    })()`;
    const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
    result = JSON.parse(r.result.value);
  }
  result.kind = KIND;
  result.port = PORT;
  result.targetTitle = chosen.t.title;
  console.log(JSON.stringify(result));
  if (OUT) fs.writeFileSync(OUT, JSON.stringify(result, null, 2), 'utf8');
  chosen.ws.close();
  process.exit(0);
})().catch(e => { console.error('PERF_ERR', e && e.stack || String(e)); process.exit(1); });
