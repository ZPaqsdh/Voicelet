// 设置页可见解释文字预算（开发门禁）：.sub/.note/.sw-label 可见字数合计 <=500（基线 1139，2026-12-21 整改后目标）。
// 用法：node verify/ui-copy-budget.js
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const HTML = path.join(ROOT, 'app', 'ui', 'index.html');
const LIMIT = 500;
const h = fs.readFileSync(HTML, 'utf8');
const classes = ['sub', 'note', 'sw-label'];
let total = 0; const per = {};
for (const c of classes) {
  const re = new RegExp(`<[^>]*class="[^"]*\\b${c}\\b[^"]*"[^>]*>([\\s\\S]*?)<\\/[^>]+>`, 'g');
  let sum = 0, n = 0, m;
  while ((m = re.exec(h)) !== null) {
    const t = m[1].replace(/<[^>]+>/g, '').replace(/\s+/g, ' ').trim();
    sum += t.length; n++;
  }
  per[c] = { n, sum }; total += sum;
}
console.log(JSON.stringify({ total, limit: LIMIT, per }));
if (total > LIMIT) { console.error(`FAIL ui-copy-budget: visible explanation text ${total} > ${LIMIT}`); process.exit(1); }
console.log(`PASS ui-copy-budget: ${total} <= ${LIMIT} (baseline 1139)`);
