const fs = require('fs');
const file = process.argv[2] || 'D:/AAA/APP/Voicelet/verify/dom5.html';
const s = fs.readFileSync(file, 'utf8');
const m = s.match(/<pre id="testresult">TESTRESULT:([\s\S]*?)<\/pre>/);
if (!m) {
  console.log('NO RESULT');
  const p = s.match(/<pre id="pageerr">([\s\S]*?)<\/pre>/);
  if (p) console.log('PAGEERR', p[1]);
  const t = [...s.matchAll(/<i class="tp">([^<]*)<\/i>/g)].map(x => x[1]);
  console.log('progress', t.length, t.join(','));
  process.exit(0);
}
const R = JSON.parse(m[1]);
const fail = R.filter(x => !x.pass);
console.log('TOTAL', R.length, 'FAIL', fail.length);
R.forEach(x => console.log((x.pass ? 'PASS' : 'FAIL'), x.name, x.detail || ''));
