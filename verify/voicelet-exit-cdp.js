const PORT = 9333;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  let pages;
  for (let i = 0; i < 50; i++) {
    try {
      pages = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      if (pages && pages.some((p) => p.title === 'Voicelet')) break;
    } catch (_) {}
    await sleep(300);
  }
  const page = pages && pages.find((p) => p.title === 'Voicelet');
  if (!page) throw new Error('no main page');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0; const pend = new Map();
  const send = (method, params) => new Promise((res) => { const mid = ++id; pend.set(mid, res); ws.send(JSON.stringify({ id: mid, method, params: params || {} })); });
  ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pend.has(m.id)) { pend.get(m.id)(m.result); pend.delete(m.id); } };
  await new Promise((r) => (ws.onopen = r));
  const r = await send('Runtime.evaluate', { expression: 'send({cmd:"exit"})', returnByValue: true });
  console.log('EXIT_CMD', JSON.stringify(r));
  ws.close();
  process.exit(0);
})().catch((e) => { console.error('ERR', String(e)); process.exit(1); });
