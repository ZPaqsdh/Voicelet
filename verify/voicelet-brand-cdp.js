const PORT = 9333;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const fs = require('fs');

(async () => {
  let pages;
  for (let i = 0; i < 50; i++) {
    try {
      pages = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
      if (pages && pages.some((p) => p.type === 'page')) break;
    } catch (_) {}
    await sleep(300);
  }
  const page =
    pages &&
    (pages.find((p) => p.type === 'page' && p.title === 'Voicelet') ||
      pages.find((p) => p.type === 'page' && /\/ui\/index\.html/.test(p.url)) ||
      pages.find((p) => p.type === 'page' && p.title !== 'Voicelet Preview' && p.title !== 'Voicelet Bar'));
  if (!page) throw new Error('no Voicelet main WebView2 page');

  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const exceptions = [];
  const send = (method, params) =>
    new Promise((resolve) => {
      const mid = ++id;
      pending.set(mid, resolve);
      ws.send(JSON.stringify({ id: mid, method, params: params || {} }));
    });
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      pending.get(m.id)(m.result);
      pending.delete(m.id);
    } else if (m.method === 'Runtime.exceptionThrown') {
      exceptions.push(m.params.exceptionDetails.text || 'exception');
    } else if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') {
      exceptions.push(m.params.entry.text || 'log error');
    }
  };
  await new Promise((resolve) => (ws.onopen = resolve));
  await send('Runtime.enable');
  await send('Log.enable');
  await send('Page.enable');
  await sleep(800);

  const expression = `(() => {
    const q = (s) => document.querySelector(s);
    const rows = [...document.querySelectorAll('#p-about .row')];
    const versionRow = rows.find((r) => (r.querySelector('.lbl')?.textContent || '').trim() === '版本');
    const version = versionRow ? (versionRow.querySelector('span:last-child')?.textContent || '').trim() : '';
    const html = document.documentElement.outerHTML;
    const logo = q('.titlebar .logo svg');
    const brandSurfaces = [
      document.title,
      q('.titlebar .name')?.textContent || '',
      q('#p-about .sub')?.textContent || '',
      q('#logtitle')?.textContent || '',
      q('#onboard h1')?.textContent || '',
      logo ? logo.outerHTML : ''
    ].join('\\n');
    return JSON.stringify({
      url: location.href,
      title: document.title,
      name: (q('.titlebar .name')?.textContent || '').trim(),
      logoExists: !!logo,
      logoPaths: logo ? logo.querySelectorAll('path').length : 0,
      logoEyes: logo ? logo.querySelectorAll('circle').length : 0,
      about: (q('#p-about .sub')?.textContent || '').trim(),
      version,
      logTitle: (q('#logtitle')?.textContent || '').trim(),
      hasOldBrand: brandSurfaces.includes('MiniVoco') || brandSurfaces.includes('minivoco'),
      onboardingTitle: (q('#onboard h1')?.textContent || '').trim(),
      bodyTextHead: document.body.innerText.slice(0, 180)
    });
  })()`;
  const probe = await send('Runtime.evaluate', { expression: '1+1', returnByValue: true });
  console.log('PROBE', JSON.stringify(probe));
  const r = await send('Runtime.evaluate', { expression, returnByValue: true });
  console.log('EVAL', JSON.stringify(r));
  if (r && r.exceptionDetails) console.log('EVAL_EXC', JSON.stringify(r.exceptionDetails));
  console.log('BRAND', r && r.result ? r.result.value : undefined);
  console.log('EXCEPTIONS', JSON.stringify(exceptions));
  const s = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync('D:/AAA/APP/Voicelet/docs/evidence/2026-11-26-icon-directions/app-actual.png', Buffer.from(s.data, 'base64'));
  console.log('SHOT app-actual.png');
  ws.close();
  process.exit(0);
})().catch((e) => {
  console.error('ERR', String(e));
  process.exit(1);
});
