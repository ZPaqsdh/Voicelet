const fs = require('fs');
const path = require('path');

const dir = process.argv[2] || 'D:/AAA/APP/Voicelet/docs/evidence/2026-11-24-punctuation-speed';
const speeds = ['fast', 'normal', 'slow'];
const rows = [];

function clean(s) {
  return s.replace(/^\uFEFF/, '').replace(/\r?\n$/, '');
}

for (const speed of speeds) {
  const logPath = path.join(dir, `speed-${speed}.log.txt`);
  const textPath = path.join(dir, `speed-${speed}.txt`);
  if (!fs.existsSync(logPath)) throw new Error(`missing ${logPath}`);
  if (!fs.existsSync(textPath)) throw new Error(`missing ${textPath}`);
  const log = fs.readFileSync(logPath, 'utf8');
  const text = clean(fs.readFileSync(textPath, 'utf8'));
  const m = log.match(/上屏\s+(\d+)字\s+mode=(\S+)\s+speed=(\S+)\s+用时(\d+)ms/);
  if (!m) throw new Error(`no typing log line for ${speed}`);
  if (m[2] !== 'type') throw new Error(`${speed}: mode=${m[2]}, expected type`);
  if (m[3] !== speed) throw new Error(`${speed}: logged speed=${m[3]}`);
  if (!text) throw new Error(`${speed}: empty clipboard text`);
  rows.push({
    speed,
    loggedChars: +m[1],
    mode: m[2],
    loggedSpeed: m[3],
    typingMs: +m[4],
    textChars: text.length,
    text,
  });
}

const by = Object.fromEntries(rows.map(r => [r.speed, r]));
if (!(by.fast.typingMs < by.normal.typingMs && by.normal.typingMs < by.slow.typingMs)) {
  throw new Error(`typingMs not increasing: ${rows.map(r => `${r.speed}=${r.typingMs}`).join(' ')}`);
}
if (by.normal.typingMs < by.fast.typingMs * 2) {
  throw new Error(`normal/fast gap too small: ${by.fast.typingMs} -> ${by.normal.typingMs}`);
}
if (by.slow.typingMs < by.normal.typingMs * 2) {
  throw new Error(`slow/normal gap too small: ${by.normal.typingMs} -> ${by.slow.typingMs}`);
}
const texts = [...new Set(rows.map(r => r.text))];
if (texts.length !== 1) throw new Error(`text differs across speeds: ${texts.join(' | ')}`);
if (texts[0].length < 10) throw new Error(`text too short: ${texts[0]}`);
for (const r of rows) {
  if (r.textChars !== r.loggedChars) {
    throw new Error(`${r.speed}: clipboard chars ${r.textChars} != logged ${r.loggedChars}`);
  }
}

const out = {
  pass: true,
  at: new Date().toISOString(),
  speeds: rows,
  text: texts[0],
};
fs.writeFileSync(path.join(dir, 'speed-assert.json'), JSON.stringify(out, null, 2));
console.log(`SPEED_E2E PASS fast=${by.fast.typingMs}ms normal=${by.normal.typingMs}ms slow=${by.slow.typingMs}ms chars=${texts[0].length}`);
