const fs = require('fs');
const html = fs.readFileSync('D:/AAA/APP/Voicelet/prototype-html/样板A-经典双栏设置窗-v1.html', 'utf8');
const m = html.match(/function diffCandidate\(a,b\)\{[\s\S]*?\n\}/);
if (!m) { console.log('FN NOT FOUND'); process.exit(1); }
const fn = new Function('a', 'b', m[0].replace(/^function diffCandidate\(a,b\)\{/, '').replace(/\}$/, ''));
const cases = [
  ['这个魔型的中文理解能力最强。', '这个模型的中文理解能力最强。'],
  ['打开前文工作助理', '打开千问工作助理'],
  ['把音量调小一点', '把音量调小一点。'],
  ['abc魔型def', 'abc模型def']
];
for (const [a, b] of cases) console.log(JSON.stringify(a), '->', JSON.stringify(fn(a, b)));
