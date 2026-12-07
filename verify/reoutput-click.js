const PORT = process.env.CDP_PORT || '9233';
const sleep = ms => new Promise(r => setTimeout(r, ms));
(async () => {
  let t;
  for (let i = 0; i < 50; i++) { try { t = await (await fetch('http://127.0.0.1:' + PORT + '/json')).json(); break; } catch (e) { await sleep(300); } }
  const pg = t.find(x => x.title === 'Voicelet') || t.find(x => x.type === 'page');
  const ws = new WebSocket(pg.webSocketDebuggerUrl);
  let id = 0; const pend = new Map();
  const send = (m, p) => new Promise(res => { const mid = ++id; pend.set(mid, res); ws.send(JSON.stringify({ id: mid, method: m, params: p || {} })); });
  ws.onmessage = ev => { const m = JSON.parse(ev.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m.result); pend.delete(m.id); } };
  await new Promise(r => ws.onopen = r);
  const ev = async (expr) => (await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true })).result.value;
  console.log('target', pg.id, pg.title, 'hist', await ev('S.history.length'));
  await ev(`document.querySelector('.navitem[data-page="p-hist"]').click(); true`);
  await sleep(500);
  console.log('items', await ev(`document.querySelectorAll('.hist-item').length`));
  console.log('click', await ev(`(function(){var a=document.querySelector('.hist-item'); if(!a)return 'no-item'; var bs=a.querySelectorAll('.mini'); if(bs.length<3)return 'no-btn'; bs[bs.length-1].click(); return 'ok';})()`));
  await sleep(1000);
  console.log('streamtag', await ev(`document.getElementById('streamtag')?document.getElementById('streamtag').textContent:''`));
  ws.close(); process.exit(0);
})().catch(e => { console.error('ERR', e); process.exit(1); });
