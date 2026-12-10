const fs = require('fs');
const path = require('path');

const ROOT = 'D:/AAA/APP/Voicelet';
const LOG = process.argv[2] || path.join(ROOT, 'app/data/logs/voicelet.log');

if (!fs.existsSync(LOG)) {
  console.error('missing log:', LOG);
  process.exit(1);
}

const buf = fs.readFileSync(LOG);
const text = buf.toString('utf8').replace(/\u0000/g, '');
const lines = text.split(/\r?\n/);

let gatesAccepted = 0;
let previewZero = 0;
let previewNonZero = 0;
let finishedHit = 0;
let finishedMiss = 0;
let oldFinished = 0;
const firstMs = [];

for (const line of lines) {
  let m = /\[gate\].*accepted=(true|false).*preview=(\d+)字/.exec(line);
  if (m) {
    if (m[1] === 'true') {
      gatesAccepted++;
      if (Number(m[2]) === 0) previewZero++;
      else previewNonZero++;
    }
    continue;
  }
  m = /\[preview\] first partial seq=(\d+) (\d+)字 first_ms=(\d+)/.exec(line);
  if (m) {
    firstMs.push(Number(m[3]));
    continue;
  }
  m = /\[preview\] finished seq=(\d+) (\d+)字 partial=(hit|miss)/.exec(line);
  if (m) {
    if (m[3] === 'hit') finishedHit++;
    else finishedMiss++;
    continue;
  }
  if (/\[preview\] finished seq=\d+ \d+字$/.test(line)) oldFinished++;
}

function pct(list, p) {
  if (!list.length) return null;
  const a = [...list].sort((x, y) => x - y);
  const i = Math.min(a.length - 1, Math.max(0, Math.ceil((p / 100) * a.length) - 1));
  return a[i];
}

const result = {
  log: LOG,
  gatesAccepted,
  previewZero,
  previewNonZero,
  missRate: gatesAccepted ? +(previewZero / gatesAccepted).toFixed(4) : null,
  finishedHit,
  finishedMiss,
  oldFinished,
  firstMs: {
    count: firstMs.length,
    min: firstMs.length ? Math.min(...firstMs) : null,
    p50: pct(firstMs, 50),
    p90: pct(firstMs, 90),
    max: firstMs.length ? Math.max(...firstMs) : null,
  },
};

console.log(JSON.stringify(result, null, 2));
